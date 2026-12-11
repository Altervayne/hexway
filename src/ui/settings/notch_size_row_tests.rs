//! The notch's picture size row: where it sits, that only the notch reveals
//! it, what choosing a size writes, and the lock from `config.ini`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::{revealer, row_shown};
use super::rows::{Control, RowId, page_rows};
use super::target::Target;
use super::test_model::model_with;
use super::values::chosen_option;
use crate::config::{AccountLayout, BarStyle, ConfigFile, Edit, NotchSize, SettingKey, reload_config_file};
use crate::locale::Catalog;

fn notched(config_text: &[u8]) -> SettingsModel {
    let config = reload_config_file(Some(config_text)).expect("the file reads");
    let mut model = model_with(&config);
    model.settings.account.layout = AccountLayout::Notch;
    model
}

#[test]
fn the_row_follows_the_account_layout_and_owns_the_notch_size_key() {
    let rows = page_rows(Page::Start);
    let place = |id| rows.iter().position(|spec| spec.id == id).expect("on the page");
    assert_eq!(place(RowId::NotchSize), place(RowId::AccountLayout) + 1);
    let spec = rows[place(RowId::NotchSize)];
    assert_eq!(spec.key, Some(SettingKey::AccountNotchSize));
    assert_eq!(spec.control, Control::Segmented(copy::NOTCH_SIZE_CHOICES));
    assert!(!Page::Start.keys().contains(&SettingKey::AccountNotchSize), "the page reset leaves it");
    for (tag, names) in [("en", ["Small", "Medium", "Large"]), ("fr", ["Petite", "Moyenne", "Grande"])] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let said: Vec<&str> = copy::NOTCH_SIZE_CHOICES.iter().map(|key| catalog.text(*key)).collect();
        assert_eq!(said, names, "{tag}");
    }
}

#[test]
fn only_the_notch_reveals_the_row_and_the_layout_row_says_so() {
    let mut model = model_with(&ConfigFile::default());
    let catalog = Catalog::english();
    for layout in [AccountLayout::Compact, AccountLayout::Stacked, AccountLayout::Footer] {
        model.settings.account.layout = layout;
        assert!(!row_shown(&model, Page::Start, 0, RowId::NotchSize), "{layout:?}");
        let by = revealer(&model, 0, RowId::NotchSize).expect("hidden in place");
        assert_eq!(by.row, RowId::AccountLayout);
        let said = by.condition.map(|words| words.render(catalog));
        assert_eq!(said.as_deref(), Some("Shows when Account layout is Notch"));
    }
    model.settings.account.layout = AccountLayout::Notch;
    assert!(row_shown(&model, Page::Start, 0, RowId::NotchSize));
    assert_eq!(revealer(&model, 0, RowId::NotchSize), None);
}

#[test]
fn choosing_a_size_writes_it_at_once_and_the_chosen_one_writes_nothing() {
    let model = notched(b"");
    assert_eq!(chosen_option(&model, RowId::NotchSize), Some(1), "medium is the default");
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    let now = Instant::now();
    assert_eq!(view.activate(Target::Segment(RowId::NotchSize, 1), now).action, SettingsAction::None);
    for (index, size, name) in [(0, NotchSize::Small, "Small"), (2, NotchSize::Large, "Large")] {
        match view.activate(Target::Segment(RowId::NotchSize, index), now).action {
            SettingsAction::Commit { edits, label, .. } => {
                assert_eq!(edits, vec![Edit::AccountNotchSize(size)]);
                assert_eq!(label.render(Catalog::english()), format!("Notch picture size to {name}"));
            }
            other => panic!("{other:?}"),
        }
    }
    let action = view.activate(Target::Reset(RowId::NotchSize), now).action;
    assert!(matches!(action, SettingsAction::Reset { key: SettingKey::AccountNotchSize, .. }), "{action:?}");
}

#[test]
fn a_size_config_ini_sets_shows_chosen_and_answers_nothing() {
    let model = notched(b"[account]\nnotch_size = small\n");
    assert!(model.settings.is_locked(SettingKey::AccountNotchSize));
    assert_eq!(model.settings.account.notch_size, NotchSize::Small);
    assert_eq!(chosen_option(&model, RowId::NotchSize), Some(0));
    let spec = page_rows(Page::Start).iter().find(|spec| spec.id == RowId::NotchSize).copied().expect("a row");
    let text = super::content::row_text(&model, spec, None, (false, Page::Start, 0), Catalog::english());
    assert!(text.locked() && text.disabled() && text.help.contains("notch_size = small"), "{}", text.help);
}
