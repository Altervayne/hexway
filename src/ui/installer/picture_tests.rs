//! Setup's first page, its last one and the one that offers a kept version,
//! drawn as the window shows them in both languages, dark and light. With
//! `HEXWAY_PICTURES` naming a folder they are written there to be looked at.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::model::{FinishCase, InstallerFacts, InstallerFlow, InstallerPage};
use super::modules_page_tests::offered;
use super::page_tests::setup;
use super::{INSTALLER_SIZE, InstallerView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::bar::png;

/// The pictures' dots per inch, for text sharp enough to read.
const DPI: u32 = 144;

fn seen() -> InstallerFacts {
    InstallerFacts {
        folder: r"C:\Users\Me\AppData\Local\Programs\Hexway".to_owned(),
        size: 9_169_920,
        drive: r"C:\".to_owned(),
        folder_default: true,
        start_menu_recorded: true,
        ..offered(false)
    }
}

#[test]
fn the_first_and_last_pages_are_drawn_in_both_languages_dark_and_light() {
    let folder = std::env::var_os("HEXWAY_PICTURES").map(std::path::PathBuf::from);
    let device = RenderDevice::new().expect("a render device");
    let fresh = InstallerFacts { installed: None, ..seen() };
    let finish = || InstallerPage::Finish(FinishCase::default());
    let pages = [
        ("first-install", InstallerFlow::Install, InstallerPage::First, fresh.clone()),
        ("first-update", InstallerFlow::Update, InstallerPage::First, seen()),
        ("last-install", InstallerFlow::Install, finish(), fresh),
        ("last-update", InstallerFlow::Update, finish(), seen()),
        ("way-back", InstallerFlow::Repair, InstallerPage::WayBack, InstallerFacts { way_back: Some("1.3.1".to_owned()), ..seen() }),
    ];
    let pixels = |length: f32| (length * DPI as f32 / 96.0) as u32;
    let (width, height) = (pixels(INSTALLER_SIZE.width), pixels(INSTALLER_SIZE.height));
    for (name, flow, page, facts) in pages {
        for tag in ["en", "fr"] {
            for (ground, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
                let model = setup(flow, page.clone(), facts.clone());
                let catalog = Catalog::bundled(tag).expect("bundled");
                let mut view = InstallerView::new(model, catalog, BarStyle::Premium, Duration::from_millis(500));
                view.set_size(INSTALLER_SIZE);
                let drawn = device.draw_pixels_at((width, height), DPI, |context| view.draw(context, &palette)).expect("drawn");
                let rows: Vec<u8> = drawn.bytes().chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();
                assert!(rows.iter().any(|value| *value != rows[0]), "{name} {tag} {ground}: something is on it");
                if let Some(folder) = &folder {
                    std::fs::write(folder.join(format!("{name}-{tag}-{ground}.png")), png(&rows, width, height)).expect("written");
                }
            }
        }
    }
}
