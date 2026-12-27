//! A ring with an item whose module is not added, off and with its reason,
//! at rest and pointed at, written as pictures.

// -- Crate Imports --
use super::draw_tests::{drawn_view, face, view};
use super::*;
use crate::config::{BarStyle, Module};
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::bar::{png, wallpaper};
use crate::ui::copy::{NOT_ADDED_SHORT, not_added_reason};
use crate::ui::glass_frame_tests::every_glass;

/// Writes it in Premium, Console and frosted glass on both grounds, at rest
/// left and pointed at right, into the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn an_item_that_waits_for_its_module_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    let mut looks = vec![
        ("premium-dark".to_owned(), Palette::CORRIDOR, BarStyle::Premium),
        ("premium-light".to_owned(), Palette::CORRIDOR_LIGHT, BarStyle::Premium),
        ("console-dark".to_owned(), Palette::CORRIDOR, BarStyle::Console),
        ("console-light".to_owned(), Palette::CORRIDOR_LIGHT, BarStyle::Console),
    ];
    let frosted = every_glass().into_iter().filter(|(name, _)| name.starts_with("frosted"));
    looks.extend(frosted.map(|(name, glass)| (name, glass.opaque, BarStyle::Premium)));
    for (language, tag) in [("en", Catalog::english()), ("fr", Catalog::bundled("fr").expect("bundled"))] {
        let waits = RingFace { tip_why: Some(not_added_reason(Module::Hexpick).render(tag)), ..face("Pick colour", Some(tag.text(NOT_ADDED_SHORT))) };
        let faces = [Some(face("Lock", None)), Some(waits), Some(face("Snip", None)), None];
        let layout = Layout::comb(faces.len(), 0.0);
        for (name, palette, style) in &looks {
            let frames = [None, Some(Aim::Slot(1))].map(|aim| drawn_view(&device, palette, *style, &RingView { aim, ..view(&faces, &layout) }));
            let mut rows = Vec::new();
            for y in 0..400 {
                for (left, frame) in [0, 400].into_iter().zip(&frames) {
                    for x in 0..400 {
                        let own = &frame[(y * 400 + x) * 4..][..4];
                        let through = 1.0 - f32::from(own[3]) / 255.0;
                        let under = wallpaper((left + x) as f32 / 800.0, y as f32 / 400.0);
                        rows.extend([2, 1, 0].map(|channel: usize| (f32::from(own[channel]) + under[2 - channel] * through).round().min(255.0) as u8));
                    }
                }
            }
            std::fs::write(folder.join(format!("ring-not-added-{name}-{language}.png")), png(&rows, 800, 400)).expect("written");
        }
    }
}
