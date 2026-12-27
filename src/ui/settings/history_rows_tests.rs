//! The History groups: two rows after Hexsnap's recording rows and the way to
//! clear it on Modules, the switch that keeps text read from the screen writing
//! Hexsnap's key, the space the clipboard-only images take said in words (a
//! quiet placeholder first, then none, kilobytes and megabytes) and as a
//! meter, search finding the rows by English and French words, and the way to
//! the history window left out where the program has none.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::clipboard_meter::{clipboard_fill, clipboard_words};
use super::model::{ClipboardSpace, SettingsModel};
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::row_shown;
use super::rows::{RowId, page_rows};
use super::search::search_rows;
use super::target::Target;
use super::test_model;
use super::SettingsView;
use crate::config::{BarStyle, HexsnapKey};
use crate::locale::Catalog;

const MEGABYTE: u64 = 1 << 20;

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

fn with_space(space: Option<ClipboardSpace>) -> SettingsModel {
    let mut model = test_model::model();
    model.screen_tools.snap.clipboard_space = space;
    model
}

fn space(bytes: u64, images: usize) -> Option<ClipboardSpace> {
    Some(ClipboardSpace { bytes, images })
}

#[test]
fn the_history_group_closes_hexsnap_s_page_and_modules_keeps_the_way_to_clear_it() {
    let rows = page_rows(Page::Hexsnap);
    let ids: Vec<RowId> = rows.iter().map(|spec| spec.id).collect();
    assert_eq!(ids[ids.len() - 4..], [RowId::Pointer, RowId::Clicks, RowId::KeepHistoryText, RowId::ClipboardImages]);
    let modules = page_rows(Page::Modules);
    assert_eq!(modules.iter().map(|spec| spec.id).collect::<Vec<_>>(), [RowId::ModuleCards, RowId::ManageHistory]);
    let group = modules[1].group;
    assert!(rows[ids.len() - 2..].iter().all(|spec| spec.group == group), "both under the same heading");
    assert_eq!(Catalog::english().text(group), "History");
    assert_eq!(french().text(group), "Historique");
}

#[test]
fn the_switch_is_off_by_default_and_each_flip_writes_hexsnap_s_keep_text_key() {
    let mut view = SettingsView::new(test_model::model(), BarStyle::Premium, Catalog::english());
    assert!(!view.toggled(RowId::KeepHistoryText), "off until the person turns it on");
    let SettingsAction::ScreenTool { label, operation, .. } = view.activate(Target::Toggle(RowId::KeepHistoryText), Instant::now()).action else {
        panic!("a change to Hexsnap's file");
    };
    assert_eq!(label.render(Catalog::english()), "Keep text read from the screen on");
    assert_eq!(operation, HexsnapKey::KeepText.operation("true"));
    let mut model = test_model::model();
    model.screen_tools.snap.settings.keep_text = true;
    let mut on = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    assert!(on.toggled(RowId::KeepHistoryText));
    let SettingsAction::ScreenTool { label, operation, .. } = on.activate(Target::Toggle(RowId::KeepHistoryText), Instant::now()).action else {
        panic!("a change to Hexsnap's file");
    };
    assert_eq!(label.render(Catalog::english()), "Keep text read from the screen off");
    assert_eq!(operation, HexsnapKey::KeepText.operation("false"));
}

#[test]
fn the_space_used_is_a_placeholder_first_then_none_kilobytes_or_megabytes_in_each_language() {
    let english = Catalog::english();
    assert_eq!(clipboard_words(&with_space(None), english), "Counting...");
    assert_eq!(clipboard_words(&with_space(None), french()), "Calcul...");
    let cases = [
        (space(0, 0), "0 KB of 500 MB used by 0 images", "0\u{a0}Ko sur 500\u{a0}Mo utilis\u{e9}s par 0\u{a0}image"),
        (space(9, 1), "1 KB of 500 MB used by 1 image", "1\u{a0}Ko sur 500\u{a0}Mo utilis\u{e9}s par 1\u{a0}image"),
        (space(300 * 1024, 2), "300 KB of 500 MB used by 2 images", "300\u{a0}Ko sur 500\u{a0}Mo utilis\u{e9}s par 2\u{a0}images"),
        (space(212 * MEGABYTE, 38), "212 MB of 500 MB used by 38 images", "212\u{a0}Mo sur 500\u{a0}Mo utilis\u{e9}s par 38\u{a0}images"),
    ];
    for (found, in_english, in_french) in cases {
        assert_eq!(clipboard_words(&with_space(found), english), in_english);
        assert_eq!(clipboard_words(&with_space(found), french()), in_french);
    }
}

#[test]
fn the_meter_fills_to_whichever_cap_is_nearer_and_never_past_full() {
    let fill = |bytes, images| clipboard_fill(ClipboardSpace { bytes, images });
    assert_eq!(fill(0, 0), 0.0);
    assert!((fill(250 * MEGABYTE, 3) - 0.5).abs() < 1e-6, "by the bytes");
    assert!((fill(MEGABYTE, 25) - 0.5).abs() < 1e-6, "by the count of images");
    assert_eq!(fill(900 * MEGABYTE, 80), 1.0, "past both caps it is full");
}

#[test]
fn search_finds_the_rows_by_english_and_french_words() {
    let found = |query: &str, catalog: &Catalog| -> Vec<RowId> { search_rows(query, catalog).iter().map(|hit| hit.spec.id).collect() };
    let english = Catalog::english();
    assert!(found("keep text", english).contains(&RowId::KeepHistoryText));
    assert!(found("ocr", english).contains(&RowId::KeepHistoryText), "by a keyword");
    assert!(found("clipboard-only images", english).contains(&RowId::ClipboardImages));
    assert!(found("storage", english).contains(&RowId::ClipboardImages));
    assert!(found("clear history", english).contains(&RowId::ManageHistory));
    assert!(found("win v", english).contains(&RowId::ManageHistory), "the sheet's and the keywords' privacy words");
    assert!(found("manage", english).contains(&RowId::ManageHistory));
    let in_french = french();
    assert!(found("texte lu", in_french).contains(&RowId::KeepHistoryText));
    assert!(found("presse-papiers seul", in_french).contains(&RowId::ClipboardImages));
    assert!(found("effacer historique", in_french).contains(&RowId::ManageHistory));
    assert!(found("keep text", in_french).contains(&RowId::KeepHistoryText), "the English words find it in French too");
}

#[test]
fn the_way_to_the_history_window_opens_it_and_is_left_out_where_the_program_has_none() {
    let model = test_model::model();
    assert!(row_shown(&model, Page::Modules, 0, RowId::ManageHistory), "Hexway's own settings offer it");
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    assert_eq!(view.activate(Target::Button(RowId::ManageHistory), Instant::now()).action, SettingsAction::OpenModulesHistory);
    let mut module = test_model::model();
    module.screen_tools.snap.history_link_hidden = true;
    assert!(!row_shown(&module, Page::Modules, 0, RowId::ManageHistory), "no way into the window in a module's own program");
    assert!(row_shown(&module, Page::Hexsnap, 0, RowId::KeepHistoryText), "the other rows stay");
    let hidden = SettingsView::new(module, BarStyle::Premium, Catalog::english());
    assert!(hidden.find("clear history").iter().all(|hit| hit.spec.id != RowId::ManageHistory), "search does not lead to it");
}
