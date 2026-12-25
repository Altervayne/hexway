//! The bars on glass as pictures, over a stand-in for a blurred wallpaper, to
//! be looked at. Written by hand.

// -- Crate Imports --
use super::dock_reads_tests::busy_dock;
use super::on_glass_tests::{WIDTH, bar_on, every_glass, height, islands, palette_of, top_bar};
use crate::config::{BarStyle, Details};
use crate::render::theme::Palette;
use crate::render::{Color, DpiScale, Fill, LayerContent, LayerPainter, LogicalRect, RenderDevice, Shape};
use crate::ui::bar::dock::lay_tests::dock_spec;
use crate::ui::bar::{Bar, BarPainter};

/// A wallpaper far out of focus: broad patches of colour, light and dark.
pub(in crate::ui) fn wallpaper(x: f32, y: f32) -> [f32; 3] {
    let patches = [
        (0.10, 0.2, [250.0, 206.0, 150.0]), (0.30, 0.8, [40.0, 60.0, 120.0]), (0.48, 0.3, [214.0, 90.0, 70.0]),
        (0.62, 0.7, [245.0, 240.0, 235.0]), (0.80, 0.4, [20.0, 26.0, 34.0]), (0.95, 0.6, [90.0, 170.0, 150.0]),
    ];
    let (mut sum, mut weight) = ([0.0; 3], 0.0);
    for (across, down, colour) in patches {
        let share = (-((x - across) * (x - across) * 90.0 + (y - down) * (y - down) * 1.5)).exp() + 1e-4;
        weight += share;
        sum = std::array::from_fn(|index| sum[index] + colour[index] * share);
    }
    sum.map(|value| value / weight)
}

/// What the bar's window shows, its layers at rest, as rows of premultiplied
/// blue, green, red and alpha, and their width and height.
pub(super) fn composed(device: &RenderDevice, bar: &mut Bar, palette: &Palette, dpi: u32) -> (Vec<u8>, [u32; 2]) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let size = [WIDTH as f32, height(&bar.spec)].map(|length| scale.logical_to_physical(length) as u32);
    let drawn = device.draw_pixels_at((size[0], size[1]), dpi, |context| {
        let mut painter = BarPainter { bar, palette, scale };
        painter.paint_base(context)?;
        for layer in painter.scene().layers {
            match layer.content {
                LayerContent::Solid(color) => {
                    let shape = Shape::RoundedRect { bounds: layer.bounds, radius: layer.corner_radius };
                    context.fill_shape(&shape, Fill::Solid(Color { alpha: color.alpha * layer.opacity, ..color }))?;
                }
                LayerContent::Painted if layer.opacity > 0.0 => context.with_clip(layer.bounds, |context| painter.paint_layer(layer.key, context))?,
                LayerContent::Painted => {}
            }
        }
        Ok(())
    });
    (drawn.expect("a frame").bytes().to_vec(), size)
}

/// The bar's frame over `behind`, which is sharp stripes beside the glass and
/// smooth under it.
pub(super) fn picture(device: &RenderDevice, bar: &mut Bar, palette: &Palette, dpi: u32, behind: fn(f32, f32) -> [f32; 3]) -> (Vec<u8>, u32, u32) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let (content, size) = composed(device, bar, palette, dpi);
    let plates: Vec<LogicalRect> = bar.glass_plates().into_iter().map(|plate| scale.snap_rect(plate.bounds)).collect();
    let mut rows = Vec::new();
    for (at, pixel) in content.chunks_exact(4).enumerate() {
        let (x, y) = (at as u32 % size[0], at as u32 / size[0]);
        let (left, top) = (scale.physical_to_logical(x as i32), scale.physical_to_logical(y as i32));
        let behind = behind(x as f32 / size[0] as f32, y as f32 / size[1] as f32);
        let glass = plates.iter().any(|plate| left >= plate.left && left < plate.right && top >= plate.top && top < plate.bottom);
        let sharp = if !glass && (x / 6 + y / 6) % 2 == 0 { 0.8 } else { 1.0 };
        let left_over = 1.0 - f32::from(pixel[3]) / 255.0;
        rows.extend([2, 1, 0].map(|channel: usize| (f32::from(pixel[channel]) + behind[2 - channel] * sharp * left_over).round().min(255.0) as u8));
    }
    (rows, size[0], size[1])
}

/// Red, green and blue rows as a PNG file, its data stored as it is.
pub(in crate::ui) fn png(rows: &[u8], width: u32, height: u32) -> Vec<u8> {
    let raw: Vec<u8> = rows.chunks_exact(width as usize * 3).flat_map(|row| std::iter::once(0).chain(row.iter().copied())).collect();
    let mut data = vec![0x78, 0x01];
    let blocks = raw.chunks(65535).count();
    for (index, block) in raw.chunks(65535).enumerate() {
        let length = block.len() as u16;
        data.push(u8::from(index + 1 == blocks));
        data.extend(length.to_le_bytes().into_iter().chain((!length).to_le_bytes()).chain(block.iter().copied()));
    }
    let (low, high) = raw.iter().fold((1u32, 0u32), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % 65521;
        (low, (high + low) % 65521)
    });
    data.extend((high << 16 | low).to_be_bytes());
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes().into_iter().chain([8, 2, 0, 0, 0]));
    for (name, body) in [(b"IHDR", header), (b"IDAT", data), (b"IEND", Vec::new())] {
        let named: Vec<u8> = name.iter().chain(&body).copied().collect();
        let sum = named.iter().fold(u32::MAX, |sum, byte| {
            (0..8).fold(sum ^ u32::from(*byte), |sum, _| if sum & 1 == 1 { sum >> 1 ^ 0xEDB8_8320 } else { sum >> 1 })
        });
        file.extend((body.len() as u32).to_be_bytes().into_iter().chain(named).chain((!sum).to_be_bytes()));
    }
    file
}

/// Writes the dock, the top bar and an islands bar in every material on both
/// grounds at 100 and 150 percent into the folder `HEXWAY_PICTURES` names.
/// Run by hand: `cargo test --lib -- --ignored the_bars_on_glass_are_written`.
#[test]
#[ignore = "writes pictures"]
fn the_bars_on_glass_are_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        for (what, spec) in [("dock", dock_spec(BarStyle::Premium)), ("top", top_bar()), ("islands", islands(Details::NONE))] {
            let mut sheet = Vec::new();
            let (mut width, mut total) = (0, 0);
            for (_, glass) in every_glass() {
                let mut bar = bar_on(spec, Some(&glass));
                let (rows, across, down) = picture(&device, &mut bar, &palette_of(&glass, &spec), dpi, wallpaper);
                sheet.extend(rows);
                (width, total) = (across, total + down);
            }
            std::fs::write(folder.join(format!("{what}-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
        }
    }
}

/// The dock over white in every material: one icon under the pointer, one in
/// front, an error, a pause and a call for attention, and Start open.
#[test]
#[ignore = "writes pictures"]
fn the_dock_over_white_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        let mut sheet = Vec::new();
        let (mut width, mut total) = (0, 0);
        for (_, glass) in every_glass() {
            let mut bar = busy_dock(&device, &glass);
            let (rows, across, down) = picture(&device, &mut bar, &glass.dock, dpi, |_, _| [255.0; 3]);
            sheet.extend(rows);
            (width, total) = (across, total + down);
        }
        std::fs::write(folder.join(format!("dock-over-white-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
    }
}
