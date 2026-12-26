//! The App menus row: where it sits, that it is off until turned on, the form
//! it waits for, that its words say many apps have no menu to show, and its
//! pictures.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::copy::SheetLine;
use super::super::geometry::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::super::outcome::SettingsAction;
use super::super::pages::Page;
use super::super::page_words::row_help;
use super::super::row_rule::reason;
use super::super::rows::{RowId, page_rows};
use super::super::sheet::SheetOwner;
use super::super::target::Target;
use super::super::test_model::{SCREEN, model_on_screens};
use super::super::{SettingsPainter, SettingsView};
use crate::config::{BarStyle, Edit, SettingKey, reload_config_file};
use crate::locale::Catalog;
use crate::platform::{ComApartment, encode_image};
use crate::render::theme::Palette;
use crate::render::{LayerPainter, RenderDevice};

fn view(config: &str) -> SettingsView {
    let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    SettingsView::new(model_on_screens(&config, 1), BarStyle::Premium, Catalog::english())
}

#[test]
fn the_row_follows_the_shelf_s_and_the_page_s_reset_takes_it() {
    let rows = page_rows(Page::Appearance);
    let place = |id| rows.iter().position(|spec| spec.id == id).expect("on the page");
    assert_eq!(place(RowId::AppMenus), place(RowId::Shelf) + 1);
    assert_eq!(rows[place(RowId::AppMenus)].key, Some(SettingKey::AppMenus));
    assert!(Page::Appearance.keys().contains(&SettingKey::AppMenus));
}

#[test]
fn the_menus_are_off_until_turned_on_and_their_row_waits_out_of_dock_form() {
    let mut docked = view(&format!("[{SCREEN}]\nform = dock\n"));
    assert!(!docked.model.settings.dock.app_menus);
    assert_eq!(reason(&docked.model, Page::Appearance, 0, RowId::AppMenus), None);
    match docked.activate(Target::Toggle(RowId::AppMenus), Instant::now()).action {
        SettingsAction::Commit { edits, .. } => assert_eq!(edits, [Edit::AppMenus(true)]),
        other => panic!("{other:?}"),
    }
    for form in ["docked", "islands"] {
        let other = view(&format!("[{SCREEN}]\nform = {form}\n"));
        assert!(reason(&other.model, Page::Appearance, 0, RowId::AppMenus).is_some(), "{form}");
    }
}

#[test]
fn the_row_says_many_apps_have_no_menu_and_keep_the_window_s() {
    let rows = page_rows(Page::Appearance);
    let spec = rows.iter().find(|spec| spec.id == RowId::AppMenus).expect("on the page");
    let help = row_help(spec, Catalog::english()).expect("a help");
    assert!(["Browsers", "most modern apps", "none", "window menu stays"].iter().all(|part| help.contains(part)), "{help}");
    let sheet = spec.detail.expect("an info button");
    let said = |line: &SheetLine| matches!(line, SheetLine::Text(key) if Catalog::english().text(*key).contains("have no menu Hexway can read. They keep the window menu."));
    assert!(sheet.lines.iter().any(said));
}

/// Run by hand: `cargo test --lib -- --ignored the_app_menus_row_is_written`.
#[test]
#[ignore = "writes pictures"]
fn the_app_menus_row_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    for name in ["en", "fr"] {
        for (ground, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
            for (style, form, on) in [(BarStyle::Premium, "dock", false), (BarStyle::Premium, "dock", true), (BarStyle::Console, "dock", false), (BarStyle::Premium, "docked", false)] {
                for (size, at) in [(SETTINGS_SIZE, ""), (SETTINGS_MINIMUM_SIZE, "-least")] {
                    let set = if on { "[dock]\napp_menus = on\n" } else { "" };
                    let text = format!("[{SCREEN}]\nform = {form}\n{set}");
                    let config = reload_config_file(Some(text.as_bytes())).expect("the file reads");
                    let mut view = SettingsView::new(model_on_screens(&config, 1), style, Catalog::bundled(name).expect("bundled"));
                    view.set_size(size);
                    view.pending_row = Some(RowId::AppMenus);
                    let pixels = (size.width as u32 * 3 / 2, size.height as u32 * 3 / 2);
                    let lit = if on { "-on" } else { "" };
                    let look = if style == BarStyle::Console { "console" } else { "premium" };
                    for (info, said) in [(false, ""), (true, "-info")] {
                        if info {
                            view.activate(Target::Info(SheetOwner::Row(RowId::AppMenus)), Instant::now());
                        }
                        let mut frame = || device.draw_pixels_at(pixels, 144, |context| SettingsPainter { view: &mut view, palette: &palette }.paint_base(context)).expect("drawn");
                        let _ = frame();
                        let png = encode_image(&frame()).expect("encoded");
                        std::fs::write(folder.join(format!("setting-{name}-{ground}-{look}-{form}{lit}{at}{said}.png")), png).expect("written");
                    }
                }
            }
        }
    }
}
