//! The menus, lists and previews on glass as pictures, over a stand-in for a
//! blurred wallpaper and over white, to be looked at. Written by hand.

// -- Crate Imports --
use super::glass_tests::{frame, surfaces};
use crate::render::RenderDevice;
use crate::ui::bar::{png, wallpaper};
use crate::ui::glass_frame_tests::{Frame, every_glass, sheet};

/// Writes every surface in every material on both grounds at 100 and 150
/// percent into the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn the_menus_and_previews_on_glass_are_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        for (name, glass) in every_glass() {
            for (over, behind) in [("wallpaper", wallpaper as fn(f32, f32) -> [f32; 3]), ("white", |_, _| [255.0; 3]), ("black", |_, _| [0.0; 3])] {
                let draw = |(_, mut flyout): (&str, super::flyout::WindowFlyout)| {
                    flyout.set_glass(Some(glass.clone()));
                    frame(&device, &mut flyout, &glass.opaque, dpi)
                };
                let frames: Vec<Frame> = surfaces().into_iter().map(draw).collect();
                let (rows, width, height) = sheet(&frames, behind);
                let file = format!("menus-{name}-{over}-{}.png", dpi * 100 / 96);
                std::fs::write(folder.join(file), png(&rows, width, height)).expect("written");
            }
        }
    }
}
