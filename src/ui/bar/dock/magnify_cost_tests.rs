//! What a frame of a grown dock costs, measured off screen on the software
//! device: the whole dock painted again at each place of the pointer, against
//! what a layer per icon would still repaint, its plate and lines. Run by hand;
//! `render::layers::scale_cost_tests` measures the layers themselves.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnifier_tests::{dock_of, icon_pixels, painted_at};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalPoint, RenderDevice};
use crate::ui::bar::layout::BarLayout;
use crate::ui::bar::pointer::PointerEvent;

const FRAMES: u32 = 200;

#[test]
#[ignore = "a measurement, run by hand"]
fn measure_the_dock_repainted_at_every_move() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::CORRIDOR;
    for (length, apps) in [(1920.0, 9_u64), (2560.0, 48)] {
        for dpi in [96, 144, 192] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let mut bar = dock_of(dock_spec(BarStyle::Premium), apps);
            bar.set_magnify(Magnify::On);
            painted_at(&device, &mut bar, (length, dpi));
            for request in bar.wanted_window_icons(scale) {
                device.upload_image(request.key, &icon_pixels(request.pixels, request.key.is_multiple_of(2))).expect("an uploaded icon");
            }
            let (plate, _) = bar.layout.dock_plate().expect("a plate");
            let size = (scale.logical_to_physical(length) as u32, scale.logical_to_physical(128.0) as u32);
            // The rasterizing is over once the pixels are read, so a run of frames
            // in one cycle is timed with it and with a single read.
            let whole = Instant::now();
            let run = device.draw_pixels_at(size, dpi, |context| {
                (0..FRAMES).try_for_each(|frame| {
                    let x = plate.left + 10.0 + (plate.width() - 20.0) * (frame as f32 / FRAMES as f32);
                    bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y: plate.top + 30.0 } });
                    bar.magnifier_stands_at(1.0);
                    bar.draw(context, &palette)
                })
            });
            run.expect("drawn frames");
            let whole = whole.elapsed() / FRAMES;
            assert!(bar.magnifier.is_grown());
            let bare = BarLayout { elements: Vec::new(), ..bar.shown().clone() };
            let plate_only = Instant::now();
            let run = device.draw_pixels_at(size, dpi, |context| {
                (0..FRAMES).try_for_each(|_| bar.paint_layout(context, &palette, &bare))
            });
            run.expect("drawn frames");
            let plate_only = plate_only.elapsed() / FRAMES;
            println!("{length} DIP, {} icons, {dpi} dpi: whole dock {whole:?}, plate and lines alone {plate_only:?}", bar.layout.elements.len());
        }
    }
}
