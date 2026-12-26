//! The keyboard's focus on the dock and on the top bar as pictures, for eyes:
//! on an icon and on what else a bar shows, in both styles, on both grounds
//! and on glass.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::on_glass_tests::{bar_on, every_glass, palette_of, top_bar};
use super::picture_tests::{picture, png, wallpaper};
use crate::config::BarStyle;
use crate::render::RenderDevice;
use crate::render::theme::{GlassBar, Palette};
use crate::ui::bar::dock::lay_tests::dock_spec;
use crate::ui::bar::{BarSpec, KeyMove};

/// Every look on one sheet, once for each of a few places of the focus:
/// `HEXWAY_PICTURES` names the folder.
#[test]
#[ignore = "writes pictures"]
fn the_focus_on_a_bar_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    let opaque = [BarStyle::Premium, BarStyle::Console].into_iter().flat_map(|style| [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT].map(|palette| (style, palette, None)));
    let glass = every_glass().into_iter().map(|(_, glass)| (BarStyle::Premium, Palette::CORRIDOR, Some(glass)));
    let looks: Vec<(BarStyle, Palette, Option<Rc<GlassBar>>)> = opaque.chain(glass).collect();
    for dpi in [96, 144] {
        for (what, spec, moves) in [("dock", dock_spec as fn(BarStyle) -> BarSpec, [0, 3]), ("top", |style| BarSpec { aesthetic: style, ..top_bar() }, [0, 2])] {
            for (place, moves) in moves.into_iter().enumerate() {
                let mut sheet = Vec::new();
                let (mut width, mut total) = (0, 0);
                for (style, palette, glass) in &looks {
                    let spec = spec(*style);
                    let palette = glass.as_ref().map_or(*palette, |glass| palette_of(glass, &spec));
                    let mut bar = bar_on(spec, glass.as_ref());
                    picture(&device, &mut bar, &palette, dpi, wallpaper);
                    bar.move_key_focus(if place == 0 { KeyMove::First } else { KeyMove::Last });
                    for _ in 0..moves {
                        bar.move_key_focus(KeyMove::Previous);
                    }
                    let (rows, across, down) = picture(&device, &mut bar, &palette, dpi, wallpaper);
                    sheet.extend(rows);
                    (width, total) = (across, total + down);
                }
                std::fs::write(folder.join(format!("focus-{what}-{place}-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
            }
        }
    }
}
