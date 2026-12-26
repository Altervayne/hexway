//! The name of the app in front on a top bar's glass, measured on the pixels
//! it draws over white, black, pure colours and a busy wallpaper: at rest,
//! under the pointer, pressed, and with its menu open.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::dock_reads_tests::{BEHIND, Frame};
use super::on_glass_tests::{WIDTH, bar_on, every_glass, top_bar};
use super::picture_tests::{composed, picture, png, wallpaper};
use crate::render::theme::{GlassBar, contrast_ratio};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::ui::{APP_NAME_TEXT, AppMenuPart};
use crate::ui::bar::Bar;
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::widgets::AppName;

const NAME: &str = "Visual Studio Code";
/// What the pointer and the menu do to the name.
const STATES: [&str; 4] = ["at rest", "hovered", "pressed", "open"];

/// A top bar that names an app, in `state`.
fn named(device: &RenderDevice, glass: &Rc<GlassBar>, state: &str) -> Bar {
    let mut bar = bar_on(top_bar(), Some(glass));
    let width = device.text_core().measure_context().measure_text(NAME, APP_NAME_TEXT).width;
    bar.set_app_name(Some(AppName::new(NAME.to_owned(), width)));
    composed(device, &mut bar, &glass.bar, 96);
    let cell = bar.app_name_anchor().expect("the name is laid out");
    let position = LogicalPoint { x: (cell.left + cell.right) / 2.0, y: 16.0 };
    match state {
        "hovered" => drop(bar.on_mouse(PointerEvent::Moved { position })),
        "pressed" => drop(bar.on_mouse(PointerEvent::Pressed { position })),
        "open" => drop(bar.set_app_menu_open(Some(AppMenuPart::Name))),
        _ => {}
    }
    bar
}

/// The highest contrast in `part` with the ground beside it on the same row,
/// at `x`.
fn clearest(frame: &Frame, part: LogicalRect, x: f32, behind: super::dock_reads_tests::Behind) -> f32 {
    let step = frame.scale.device_pixel();
    let mut most = 1.0_f32;
    for row in 0..((part.bottom - part.top) / step) as u32 {
        let y = part.top + row as f32 * step;
        let ground = frame.shown((x, y), behind);
        for column in 0..((part.right - part.left) / step) as u32 {
            most = most.max(contrast_ratio(frame.shown((part.left + column as f32 * step, y), behind), ground));
        }
    }
    most
}

#[test]
fn an_app_s_name_reads_at_rest_hovered_pressed_and_open_over_anything() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let plain = Frame::of(&device, &mut named(&device, &glass, "at rest"), &glass.bar, 144);
        for state in STATES {
            let mut bar = named(&device, &glass, state);
            let frame = Frame::of(&device, &mut bar, &glass.bar, 144);
            let cell = bar.app_name_anchor().expect("the name");
            let words = LogicalRect { left: cell.left + 8.0, top: 9.0, right: cell.right - 26.0, bottom: 23.0 };
            let chevron = LogicalRect { left: cell.right - 20.0, top: 10.0, right: cell.right - 8.0, bottom: 22.0 };
            let beside = cell.right - 23.0;
            for (over, behind) in BEHIND {
                let (written, mark) = (clearest(&frame, words, beside, behind), clearest(&frame, chevron, beside, behind));
                assert!(written >= 4.5, "{name}, {state}, over {over}: the name {written:.2}");
                assert!(mark >= 3.0, "{name}, {state}, over {over}: the chevron {mark:.2}");
            }
            let changed = frame.pixel(beside, 16.0) != plain.pixel(beside, 16.0);
            assert_eq!(changed, state != "at rest", "{name}, {state}: its plate shows");
        }
    }
}

/// A top bar with an app's name in every material: at rest, hovered, pressed
/// and open.
#[test]
#[ignore = "writes pictures"]
fn the_top_bar_with_an_app_s_name_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        let mut sheet = Vec::new();
        let (mut width, mut total) = (0, 0);
        for (_, glass) in every_glass() {
            for state in STATES {
                let (rows, across, down) = picture(&device, &mut named(&device, &glass, state), &glass.bar, dpi, wallpaper);
                sheet.extend(rows);
                (width, total) = (across, total + down);
            }
        }
        assert_eq!(width, WIDTH * dpi / 96);
        std::fs::write(folder.join(format!("top-name-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
    }
}
