//! The line a hidden dock leaves while its look is glass: on a window of its
//! own, in the panels' colours, with nothing of the dock round it.
//! And the dock's own window, cut to its edge, never cuts into its glass.

// -- Crate Imports --
use super::dock_reads_tests::busy_dock;
use super::on_glass_tests::{AMBER, COBALT, every_glass};
use super::picture_tests::{composed, png, wallpaper};
use crate::config::BarStyle;
use crate::render::theme::{AccentChoice, AccentPreset, GlassMaterial, GlassPalettes, Ground, Rgb8, contrast_ratio, glass_palettes};
use crate::render::{DpiScale, RenderContext, RenderDevice};
use crate::ui::bar::CallKind;
use crate::ui::overlays::{DOCK_CALL_HOP, DOCK_LINE_AWAY, DOCK_LINE_BAND, DockLine, NoticeChip, draw_dock_line};
use std::time::Instant;

const WIDTH: f32 = 900.0;
const GROWN: f32 = 476.0;

fn every_opaque() -> Vec<(String, GlassPalettes)> {
    let materials = [("frosted", GlassMaterial::Frosted), ("smoked", GlassMaterial::Smoked), ("amber", AMBER), ("cobalt", COBALT)];
    let accent = AccentChoice::Preset(AccentPreset::Corridor);
    let on = |ground: Ground| materials.map(|(name, material)| (format!("{name} {ground:?}"), glass_palettes(material, ground, accent)));
    Ground::ALL.into_iter().flat_map(on).collect()
}

fn line(length: f32, calls: Vec<(f32, CallKind)>) -> DockLine {
    DockLine { line: Some((WIDTH / 2.0, length)), opacity: 1.0, call_opacity: 1.0, calls, hop: 0.0, contrast: false, on_glass: true }
}

/// What `paint` draws in a window `height` high, as premultiplied rows.
fn drawn(
    device: &RenderDevice,
    (height, dpi): (f32, u32),
    paint: impl FnMut(&mut RenderContext<'_>) -> Result<(), crate::render::Error>,
) -> (Vec<u8>, [u32; 2]) {
    let size = [WIDTH, height].map(|length| DpiScale::from_dots_per_inch(dpi).logical_to_physical(length) as u32);
    let pixels = device.draw_pixels_at((size[0], size[1]), dpi, paint).expect("drawn");
    (pixels.bytes().to_vec(), size)
}

/// The colour of `pixel` over `under`.
fn over(pixel: &[u8], under: [f32; 3]) -> Rgb8 {
    let left = 1.0 - f32::from(pixel[3]) / 255.0;
    let level = |own: u8, under: f32| (f32::from(own) + under * left).round().min(255.0) as u8;
    Rgb8::new(level(pixel[2], under[0]), level(pixel[1], under[1]), level(pixel[0], under[2]))
}

#[test]
fn the_line_stands_alone_and_it_or_its_halo_is_seen_on_any_grey() {
    let device = RenderDevice::new().expect("a render device");
    for (name, palettes) in every_opaque() {
        for (dpi, length) in [(96, DOCK_LINE_AWAY), (144, GROWN)] {
            let shown = line(length, vec![(WIDTH / 2.0 + 60.0, CallKind::Error)]);
            let (rows, [width, height]) = drawn(&device, (DOCK_LINE_BAND, dpi), |context| draw_dock_line(context, &palettes.panel, &shown));
            let scale = DpiScale::from_dots_per_inch(dpi);
            let rise = scale.logical_to_physical(5.0) as u32;
            for (at, pixel) in rows.chunks_exact(4).enumerate() {
                let (x, y) = (scale.physical_to_logical((at as u32 % width) as i32), at as u32 / width);
                let on_line = height - y <= rise && (x - WIDTH / 2.0).abs() <= length / 2.0 + 2.0;
                let on_call = (x - WIDTH / 2.0 - 60.0).abs() <= 8.0;
                assert!(on_line || on_call || pixel == [0; 4], "{name} {dpi}: {pixel:?} at {x} {y}");
            }
            let mut least = f32::MAX;
            for level in (0..=255).step_by(5).map(|level| level as f32) {
                let ground = [level; 3];
                let bare = Rgb8::new(level as u8, level as u8, level as u8);
                let column = |y: u32| ((y * width + width / 2) * 4) as usize;
                let seen = (height - rise..height).map(|y| contrast_ratio(over(&rows[column(y)..column(y) + 4], ground), bare));
                let most = seen.fold(1.0, f32::max);
                least = least.min(most);
            }
            println!("NOTE {least:.2} {name} {dpi}");
            assert!(least >= 2.0, "{name} {dpi}: {least:.2}");
        }
    }
}

#[test]
fn a_dock_s_glass_lies_whole_in_the_part_its_window_is_cut_to_and_clear_of_the_edge_s_rows() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let mut bar = busy_dock(&device, &glass);
        for dpi in [96, 120, 144, 192] {
            composed(&device, &mut bar, &glass.dock, dpi);
            let reach = bar.drawn_reach(Instant::now()).expect("a dock is cut to what it draws");
            for plate in bar.glass_plates() {
                let bounds = plate.bounds;
                let inside = reach.iter().any(|part| {
                    part.left <= bounds.left && part.right >= bounds.right && part.top <= bounds.top && part.bottom >= bounds.bottom
                });
                assert!(inside, "{name} {dpi}: {bounds:?} in {reach:?}");
                // The rows given to what lies under the dock as it leaves are 4
                // DIPs at most.
                assert!(bounds.bottom <= bar.bar_size.height - 4.0, "{name} {dpi}: {bounds:?}");
            }
        }
    }
}

/// The line over a wallpaper in every material: away, grown under the
/// pointer, with calls, and with the words of the first time.
#[test]
#[ignore = "writes pictures"]
fn a_hidden_dock_s_line_is_written_as_pictures() {
    const WORDS: &str = "Rest the pointer on the edge, or press Win + Space";
    const HEIGHT: f32 = 72.0;
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        let (mut sheet, mut width, mut total) = (Vec::new(), 0, 0);
        for (_, palettes) in every_opaque() {
            let calls = vec![(WIDTH / 2.0 + 60.0, CallKind::Error), (WIDTH / 2.0 + 110.0, CallKind::Paused), (WIDTH / 2.0 + 160.0, CallKind::Attention)];
            for (shown, words) in [
                (line(DOCK_LINE_AWAY, Vec::new()), false),
                (line(GROWN, Vec::new()), false),
                (DockLine { hop: DOCK_CALL_HOP / 2.0, ..line(GROWN, calls) }, false),
                (line(DOCK_LINE_AWAY, Vec::new()), true),
            ] {
                let (strip, size) = drawn(&device, (HEIGHT, dpi), |context| draw_dock_line(context, &palettes.panel, &shown));
                let scale = DpiScale::from_dots_per_inch(dpi);
                let mut chip = NoticeChip::new(WORDS.to_owned(), Vec::new(), BarStyle::Premium);
                let (wide, high) = chip.window_size(&device.text_core().measure_context(), WIDTH);
                let chip_size = [wide, high].map(|length| scale.logical_to_physical(length) as u32);
                let chip = device.draw_pixels_at((chip_size[0], chip_size[1]), dpi, |context| chip.draw(context, &palettes.panel)).expect("words");
                let left = (size[0] - chip_size[0]) / 2;
                for (at, pixel) in strip.chunks_exact(4).enumerate() {
                    let (x, y) = (at as u32 % size[0], at as u32 / size[0]);
                    let mut colour = over(pixel, wallpaper(x as f32 / size[0] as f32, y as f32 / size[1] as f32));
                    if words && x >= left && x < left + chip_size[0] && y < chip_size[1] {
                        let from = ((y * chip_size[0] + x - left) * 4) as usize;
                        colour = over(&chip.bytes()[from..from + 4], [colour.red, colour.green, colour.blue].map(f32::from));
                    }
                    sheet.extend([colour.red, colour.green, colour.blue]);
                }
                (width, total) = (size[0], total + size[1]);
            }
        }
        std::fs::write(folder.join(format!("hidden-dock-line-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
    }
}
