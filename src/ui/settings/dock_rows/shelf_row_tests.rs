//! The File shelf row: where it sits, that it is off until turned on, and the
//! form it waits for.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::outcome::SettingsAction;
use super::super::pages::Page;
use super::super::row_rule::reason;
use super::super::rows::{RowId, page_rows};
use super::super::target::Target;
use super::super::test_model::{SCREEN, model_on_screens};
use crate::config::{BarStyle, Edit, SettingKey, reload_config_file};
use crate::locale::Catalog;

fn view(config: &str) -> SettingsView {
    let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    SettingsView::new(model_on_screens(&config, 1), BarStyle::Premium, Catalog::english())
}

#[test]
fn the_row_follows_the_dock_s_others_and_the_page_s_reset_takes_it() {
    let rows = page_rows(Page::Appearance);
    let place = |id| rows.iter().position(|spec| spec.id == id).expect("on the page");
    assert_eq!(place(RowId::Shelf), place(RowId::DockRoom) + 1);
    assert_eq!(rows[place(RowId::Shelf)].key, Some(SettingKey::Shelf));
    assert!(Page::Appearance.keys().contains(&SettingKey::Shelf));
}

#[test]
fn the_shelf_is_off_until_turned_on_and_its_row_waits_with_a_reason_out_of_dock_form() {
    let mut docked = view(&format!("[{SCREEN}]\nform = dock\n"));
    assert!(!docked.model.settings.dock.shelf);
    assert_eq!(reason(&docked.model, Page::Appearance, 0, RowId::Shelf), None);
    match docked.activate(Target::Toggle(RowId::Shelf), Instant::now()).action {
        SettingsAction::Commit { edits, .. } => assert_eq!(edits, [Edit::Shelf(true)]),
        other => panic!("{other:?}"),
    }
    for form in ["docked", "islands"] {
        let other = view(&format!("[{SCREEN}]\nform = {form}\n"));
        assert!(reason(&other.model, Page::Appearance, 0, RowId::Shelf).is_some(), "{form}");
        let same = reason(&other.model, Page::Appearance, 0, RowId::Magnification).map(|reason| reason.text);
        assert_eq!(reason(&other.model, Page::Appearance, 0, RowId::Shelf).map(|reason| reason.text), same, "{form}");
    }
}
