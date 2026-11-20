//! Drawing a picture of any size into pixels the CPU can read: a document
//! flattened for a file or the clipboard. It draws at 96 DPI, so one DIP is
//! one pixel, in square tiles: each tile draws the whole picture through the
//! same paint, shifted so the tile's region lands in one reused target, and
//! is read back once into its place in the result. Tiles meet on whole
//! pixels, so a stroke across their edge rasterizes as it would in one piece.

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::LogicalPoint;
use super::offscreen::read_back;
use super::render_context::RenderContext;
use crate::platform::ImagePixels;

/// The side of the tiles a picture past `LARGE_PICTURE` pixels draws in, so
/// no tile takes long.
const LARGE_TILE_SIDE: u32 = 2048;
const LARGE_PICTURE: u64 = 16 << 20;
/// A side the tests tile a small picture at, to cross a tile's edge.
#[cfg(test)]
const TILE_SIDE: u32 = 4096;

/// One DIP to one pixel.
const PICTURE_DPI: u32 = 96;

/// The side of the tiles a picture of `width` by `height` pixels draws in on
/// a device whose bitmaps reach `limit` a side: one tile for a picture up to
/// `LARGE_PICTURE` pixels, whatever its shape, unless it is wider than the
/// device allows; smaller tiles above.
fn tile_side_for(width: u32, height: u32, limit: u32) -> u32 {
    let side = if u64::from(width) * u64::from(height) > LARGE_PICTURE { LARGE_TILE_SIDE } else { width.max(height) };
    side.min(limit)
}

impl RenderDevice {
    /// Draw `paint` into a transparent picture `width` by `height` pixels at
    /// 96 DPI and read the pixels back. `paint` runs once per tile and draws
    /// the whole picture each time; the tile clips it. A failed tile, a lost
    /// device among them, fails the whole picture and returns no pixels.
    pub fn draw_pixels_sized(
        &self,
        width: u32,
        height: u32,
        paint: impl FnMut(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<ImagePixels, Error> {
        // SAFETY: a plain query on the device context.
        let limit = unsafe { self.device_context().GetMaximumBitmapSize() };
        self.draw_pixels_tiled(width, height, tile_side_for(width, height, limit), paint)
    }

    /// `draw_pixels_sized` in tiles `tile_side` pixels a side.
    pub(super) fn draw_pixels_tiled(
        &self,
        width: u32,
        height: u32,
        tile_side: u32,
        mut paint: impl FnMut(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<ImagePixels, Error> {
        if width == 0 || height == 0 || tile_side == 0 {
            return Err(Error::DrawFailed(0));
        }
        let (target, readable) =
            self.offscreen_bitmaps(width.min(tile_side), height.min(tile_side), PICTURE_DPI)?;
        let pitch = width as usize * 4;
        let mut bytes = vec![0; pitch * height as usize];
        for top in (0..height).step_by(tile_side as usize) {
            for left in (0..width).step_by(tile_side as usize) {
                let tile_width = tile_side.min(width - left);
                let tile_height = tile_side.min(height - top);
                let origin = LogicalPoint {
                    x: -(left as f32),
                    y: -(top as f32),
                };
                self.draw_offscreen(&target, PICTURE_DPI, origin, tile_width, tile_height, &mut paint)?;
                let start = top as usize * pitch + left as usize * 4;
                read_back(&readable, &target, tile_width, tile_height, &mut bytes[start..], pitch)?;
            }
        }
        ImagePixels::new(width, height, bytes).ok_or(Error::DrawFailed(0))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::time::{Duration, Instant};

    // -- Crate Imports --
    use super::{LARGE_TILE_SIDE, TILE_SIDE, tile_side_for};
    use crate::platform::ImagePixels;
    use crate::render::big_image::Sampling;
    use crate::render::canvas::DocumentView;
    use crate::render::canvas_path::{OwnedPath, PathCap, PathFinish, PathJoin};
    use crate::render::device::create_d3d_device_of_type;
    use crate::render::{Color, Error, LogicalPoint, LogicalRect, LogicalSize, RenderContext, RenderDevice};

    // -- Windows Imports --
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;

    const BASE_KEY: u64 = 1;

    fn point(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    const ROUND: PathFinish = PathFinish { cap: PathCap::Round, join: PathJoin::Round, miter_limit: 4.0 };
    const SQUARE: PathFinish = PathFinish { cap: PathCap::Square, join: PathJoin::Round, miter_limit: 4.0 };
    const MITRED: PathFinish = PathFinish { cap: PathCap::Flat, join: PathJoin::Miter, miter_limit: 4.0 };

    /// A mark as the editor would hand it to the canvas.
    enum Mark {
        Stroke(OwnedPath, f32, Color, PathFinish),
        Fill(OwnedPath, Color),
        Ellipse(LogicalPoint, LogicalSize, f32, Color),
    }

    fn paint_mark(context: &mut RenderContext<'_>, mark: &Mark) -> Result<(), Error> {
        match mark {
            Mark::Stroke(path, width, color, finish) => context.stroke_path(path, *width, *color, *finish),
            Mark::Fill(path, color) => context.fill_path(path, *color),
            Mark::Ellipse(center, radii, width, color) => context.stroke_ellipse(*center, *radii, *width, *color),
        }
    }

    /// The base image under `BASE_KEY`, then `marks`, under an identity view.
    fn paint_document(context: &mut RenderContext<'_>, size: (u32, u32), marks: &[Mark]) -> Result<(), Error> {
        context.with_document(DocumentView::IDENTITY, |document| {
            let whole = LogicalRect { left: 0.0, top: 0.0, right: size.0 as f32, bottom: size.1 as f32 };
            document.draw_image_scaled(BASE_KEY, whole, whole, Sampling::Nearest)?;
            marks.iter().try_for_each(|mark| paint_mark(document, mark))
        })
    }

    /// An opaque image whose every pixel differs from its neighbours.
    fn gradient_image(width: u32, height: u32) -> ImagePixels {
        let mut bytes = vec![255; width as usize * height as usize * 4];
        for (index, pixel) in bytes.chunks_exact_mut(4).enumerate() {
            let (x, y) = (index % width as usize, index / width as usize);
            pixel[0] = x as u8;
            pixel[1] = y as u8;
            pixel[2] = (x / 256 + y / 256) as u8;
        }
        ImagePixels::new(width, height, bytes).expect("a whole image")
    }

    /// `count` marks of six kinds spread over `width` by `height`: pen,
    /// highlighter, arrow, rectangle, ellipse and step, from a fixed seed.
    fn mixed_marks(width: u32, height: u32, count: usize) -> Vec<Mark> {
        let mut seed = 0x2545_f491_u32;
        let mut next = move |limit: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * limit
        };
        let red = Color::from_rgb8(230, 40, 40);
        let yellow = Color::from_rgb8(250, 220, 0).with_alpha(0.4);
        (0..count)
            .map(|index| {
                let start = point(next(width as f32), next(height as f32));
                match index % 6 {
                    0 | 1 => {
                        let mut path = OwnedPath::new();
                        path.move_to(start);
                        let mut at = start;
                        for _ in 0..if index % 6 == 0 { 60 } else { 30 } {
                            let control = point(at.x + next(24.0) - 12.0, at.y + next(24.0) - 12.0);
                            at = point(control.x + next(24.0) - 12.0, control.y + next(24.0) - 12.0);
                            path.quad_to(control, at);
                        }
                        if index % 6 == 0 { Mark::Stroke(path, 4.0, red, ROUND) } else { Mark::Stroke(path, 20.0, yellow, SQUARE) }
                    }
                    2 => {
                        let mut head = OwnedPath::new();
                        head.move_to(start)
                            .line_to(point(start.x - 20.0, start.y - 8.0))
                            .line_to(point(start.x - 20.0, start.y + 8.0))
                            .close();
                        let mut shaft = OwnedPath::new();
                        shaft.move_to(point(start.x - 200.0, start.y - 60.0)).line_to(point(start.x - 19.0, start.y));
                        if index % 12 == 2 { Mark::Stroke(shaft, 4.0, red, MITRED) } else { Mark::Fill(head, red) }
                    }
                    3 => {
                        let (right, bottom) = (start.x + next(400.0), start.y + next(300.0));
                        let mut path = OwnedPath::new();
                        path.move_to(start)
                            .line_to(point(right, start.y))
                            .line_to(point(right, bottom))
                            .line_to(point(start.x, bottom))
                            .close();
                        Mark::Stroke(path, 4.0, red, MITRED)
                    }
                    4 => Mark::Ellipse(start, LogicalSize { width: next(200.0) + 10.0, height: next(150.0) + 10.0 }, 4.0, red),
                    _ => {
                        let mut path = OwnedPath::new();
                        path.move_to(point(start.x - 8.0, start.y - 14.0));
                        for (x, y) in [(8.0, -14.0), (16.0, 0.0), (8.0, 14.0), (-8.0, 14.0), (-16.0, 0.0)] {
                            path.line_to(point(start.x + x, start.y + y));
                        }
                        path.close();
                        Mark::Fill(path, red)
                    }
                }
            })
            .collect()
    }

    #[test]
    fn a_picture_past_16_megapixels_draws_in_smaller_tiles() {
        const LIMIT: u32 = 16384;
        assert_eq!(tile_side_for(4096, 4096, LIMIT), 4096, "16 MP exactly is one tile");
        assert_eq!(tile_side_for(5120, 2880, LIMIT), 5120, "14.7 MP is one tile whatever its shape");
        assert_eq!(tile_side_for(5000, 300, LIMIT), 5000);
        assert_eq!(tile_side_for(16384, 1000, LIMIT), 16384);
        assert_eq!(tile_side_for(20000, 500, LIMIT), LIMIT, "wider than the device allows: tiled at its limit");
        assert_eq!(tile_side_for(5760, 3600, LIMIT), LARGE_TILE_SIDE, "20.7 MP is tiled at 2048");
        assert_eq!(tile_side_for(11520, 2160, LIMIT), LARGE_TILE_SIDE, "24.9 MP");
        assert_eq!(tile_side_for(8000, 8000, LIMIT), LARGE_TILE_SIDE, "64 MP");
        assert_eq!(tile_side_for(8000, 8000, 1024), 1024, "a small device keeps to its own limit");
    }

    #[test]
    fn a_tiled_picture_matches_the_same_picture_read_back_in_one_tile() {
        let device = RenderDevice::new().expect("a render device");
        let size = (5000, 300);
        device.upload_big_image(BASE_KEY, &gradient_image(size.0, size.1)).expect("uploaded");
        let marks = mixed_marks(size.0, size.1, 120);
        let mut tiles = 0;
        let tiled = device
            .draw_pixels_tiled(size.0, size.1, TILE_SIDE, |context| {
                tiles += 1;
                paint_document(context, size, &marks)
            })
            .expect("drawn in tiles");
        assert_eq!(tiles, 2, "5000 wide is two tiles of {TILE_SIDE}");
        let whole = device
            .draw_pixels_tiled(size.0, size.1, 8192, |context| paint_document(context, size, &marks))
            .expect("drawn in one tile");
        let differences: Vec<(usize, u8)> = tiled
            .bytes()
            .iter()
            .zip(whole.bytes())
            .enumerate()
            .filter(|(_, (first, second))| first != second)
            .map(|(index, (first, second))| (index, first.abs_diff(*second)))
            .collect();
        let largest = differences.iter().map(|(_, difference)| *difference).max().unwrap_or(0);
        let mut pixels: Vec<usize> = differences.iter().map(|(index, _)| index / 4).collect();
        pixels.dedup();
        let near_edge = pixels.iter().filter(|pixel| (*pixel % 5000).abs_diff(TILE_SIDE as usize) <= 2).count();
        // The second tile draws its edges 4096 lower, where floats hold finer
        // steps, so an antialiased edge pixel may take a slightly different
        // coverage; nothing else may move.
        assert_eq!(near_edge, 0, "pixels that differ beside the tiles' edge");
        assert!(pixels.len() <= 64, "{} of {} pixels differ", pixels.len(), size.0 * size.1);
        assert!(largest <= 32, "an edge pixel differs by {largest}");
    }

    #[test]
    fn a_stroke_across_a_tile_edge_shows_no_seam() {
        let device = RenderDevice::new().expect("a render device");
        let (width, height) = (TILE_SIDE + 100, 40);
        let mut level = OwnedPath::new();
        level.move_to(point(4000.0, 10.3)).line_to(point(4200.0, 10.3));
        let mut slant = OwnedPath::new();
        slant.move_to(point(4060.0, 18.0)).line_to(point(4130.0, 35.0));
        let white = Color::from_rgb8(255, 255, 255);
        let drawn = device
            .draw_pixels_tiled(width, height, TILE_SIDE, |context| {
                context.with_document(DocumentView::IDENTITY, |document| {
                    document.stroke_path(&level, 5.0, white, ROUND)?;
                    document.stroke_path(&slant, 3.0, white, ROUND)
                })
            })
            .expect("drawn");
        assert_eq!((drawn.width(), drawn.height()), (width, height));
        let alpha = |x: u32, y: u32| drawn.bytes()[(y * width + x) as usize * 4 + 3];
        for y in 0..20 {
            let row: Vec<u8> = (TILE_SIDE - 2..TILE_SIDE + 2).map(|x| alpha(x, y)).collect();
            assert!(row.iter().all(|value| *value == row[0]), "row {y} across the edge: {row:?}");
        }
        assert_eq!(alpha(TILE_SIDE, 10), 255, "the level stroke's core");
        let slant_column = |x: u32| (18..36).map(|y| alpha(x, y) as u32).sum::<u32>();
        let (before, after) = (slant_column(TILE_SIDE - 1), slant_column(TILE_SIDE));
        assert!(before > 0 && before.abs_diff(after) < 64, "the slanted stroke carries on: {before} then {after}");
    }

    #[test]
    fn a_picture_taller_than_a_tile_shows_no_seam_and_keeps_its_rows() {
        let device = RenderDevice::new().expect("a render device");
        let (width, height) = (300, 5000);
        let mut upright = OwnedPath::new();
        upright.move_to(point(10.3, 4000.0)).line_to(point(10.3, 4200.0));
        let mut slant = OwnedPath::new();
        slant.move_to(point(18.0, 4060.0)).line_to(point(35.0, 4130.0));
        // Wholly in the lower tiles, so it lands only through their row offset.
        let mut block = OwnedPath::new();
        block
            .move_to(point(100.0, 4500.0))
            .line_to(point(110.0, 4500.0))
            .line_to(point(110.0, 4510.0))
            .line_to(point(100.0, 4510.0))
            .close();
        let white = Color::from_rgb8(255, 255, 255);
        let mut tiles = 0;
        let drawn = device
            .draw_pixels_tiled(width, height, TILE_SIDE, |context| {
                tiles += 1;
                context.with_document(DocumentView::IDENTITY, |document| {
                    document.stroke_path(&upright, 5.0, white, ROUND)?;
                    document.stroke_path(&slant, 3.0, white, ROUND)?;
                    document.fill_path(&block, white)
                })
            })
            .expect("drawn");
        assert_eq!(tiles, 2, "5000 tall is two tiles of {TILE_SIDE}");
        assert_eq!((drawn.width(), drawn.height()), (width, height));
        let alpha = |x: u32, y: u32| drawn.bytes()[(y * width + x) as usize * 4 + 3];
        for x in 0..20 {
            let column: Vec<u8> = (TILE_SIDE - 2..TILE_SIDE + 2).map(|y| alpha(x, y)).collect();
            assert!(column.iter().all(|value| *value == column[0]), "column {x} across the edge: {column:?}");
        }
        assert_eq!(alpha(10, TILE_SIDE), 255, "the upright stroke's core");
        let slant_row = |y: u32| (18..36).map(|x| alpha(x, y) as u32).sum::<u32>();
        let (before, after) = (slant_row(TILE_SIDE - 1), slant_row(TILE_SIDE));
        assert!(before > 0 && before.abs_diff(after) < 64, "the slanted stroke carries on: {before} then {after}");
        assert_eq!((alpha(100, 4500), alpha(109, 4509)), (255, 255), "the block's corners");
        assert_eq!((alpha(100, 4499), alpha(100, 4510), alpha(99, 4500)), (0, 0, 0), "nothing past the block");
    }

    /// A device on the GPU, which only a by-hand test may open.
    fn hardware_device() -> Option<RenderDevice> {
        let device = create_d3d_device_of_type(D3D_DRIVER_TYPE_HARDWARE).ok()?;
        RenderDevice::on(device, D3D_DRIVER_TYPE_HARDWARE).ok()
    }

    /// One timed flatten of `marks` over the base image: the whole run and
    /// its slowest tile, each tile timed from its paint to the next one's.
    fn timed_flatten(device: &RenderDevice, size: (u32, u32), marks: &[Mark]) -> (Duration, Duration) {
        let mut starts = Vec::new();
        let begin = Instant::now();
        let pixels = device
            .draw_pixels_sized(size.0, size.1, |context| {
                starts.push(Instant::now());
                paint_document(context, size, marks)
            })
            .expect("flattened");
        let end = Instant::now();
        drop(pixels);
        starts.push(end);
        let slowest_tile = starts.windows(2).map(|pair| pair[1] - pair[0]).max().unwrap_or_default();
        (end - begin, slowest_tile)
    }

    fn median(mut values: Vec<Duration>) -> Duration {
        values.sort();
        values[values.len() / 2]
    }

    /// Times a flatten (the base image and 500 mixed marks, drawn in tiles
    /// and read back) at 11520 x 2160 and 8000 x 8000 on the GPU and on
    /// WARP: after one untimed run, five timed ones, giving the median total,
    /// the median of each run's slowest tile, and the worst tile of all. Run
    /// by hand: `cargo test --release --lib flatten_timing -- --ignored --nocapture`.
    #[test]
    #[ignore = "opens a GPU device and times it; run by hand with --ignored --nocapture"]
    fn flatten_timing() {
        let mut devices = Vec::new();
        match hardware_device() {
            Some(device) => devices.push(("hardware", device)),
            None => println!("flatten timing: no hardware device"),
        }
        devices.push(("warp", RenderDevice::new().expect("a WARP device")));
        let milliseconds = |duration: Duration| duration.as_secs_f64() * 1000.0;
        for (name, device) in &devices {
            for size in [(11520, 2160), (8000, 8000)] {
                device.upload_big_image(BASE_KEY, &gradient_image(size.0, size.1)).expect("uploaded");
                let marks = mixed_marks(size.0, size.1, 500);
                timed_flatten(device, size, &marks);
                let (totals, tiles): (Vec<Duration>, Vec<Duration>) =
                    (0..5).map(|_| timed_flatten(device, size, &marks)).unzip();
                device.release_big_image(BASE_KEY);
                let worst_tile = tiles.iter().copied().max().unwrap_or_default();
                let runs: Vec<String> = totals.iter().map(|run| format!("{:.0}", milliseconds(*run))).collect();
                println!(
                    "flatten timing: device {name}, {} x {}: median total {:.0} ms (runs {}), median slowest tile \
                     {:.0} ms, worst tile {:.0} ms",
                    size.0,
                    size.1,
                    milliseconds(median(totals)),
                    runs.join(", "),
                    milliseconds(median(tiles)),
                    milliseconds(worst_tile)
                );
            }
        }
    }
}
