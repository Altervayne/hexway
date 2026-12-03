//! The Account layout row: where it sits, its thumbnails' order, what choosing
//! one writes, the lock from `config.ini`, the keys, the note under the
//! notch and the words' room in every language.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::account_layout_row::{LAYOUTS, chosen, control_size, main_bar_on_top, neighbour};
use super::copy;
use super::layout::{Block, LayoutInput, lay_out};
use super::model::SettingsModel;
use super::outcome::SettingsAction;
use super::pages::Page;
use super::rows::{Control, RowId, page_rows};
use super::target::Target;
use super::test_model::{model_on_screens, model_with};
use super::{SettingsView, geometry};
use crate::config::{AccountLayout, BarStyle, ConfigFile, DockEdge, Edit, SettingKey, reload_config_file};
use crate::locale::Catalog;
use crate::render::{LogicalRect, RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn view_of(model: SettingsModel) -> SettingsView {
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    view.hits = (0..LAYOUTS.len())
        .map(|index| {
            let left = index as f32 * 100.0;
            let cell = LogicalRect { left, top: 0.0, right: left + 90.0, bottom: 80.0 };
            (cell, Target::Segment(RowId::AccountLayout, index))
        })
        .collect();
    view
}

fn locked_model() -> SettingsModel {
    let config = reload_config_file(Some(b"[account]\nlayout = stacked\n")).expect("the file reads");
    model_with(&config)
}

fn press(key: StartKey) -> StartKeyEvent {
    StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false }
}

fn committed(action: SettingsAction) -> (Vec<Edit>, String) {
    match action {
        SettingsAction::Commit { edits, label, .. } => (edits, label.render(Catalog::english())),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_row_follows_the_account_picture_and_owns_the_layout_key() {
    let rows = page_rows(Page::Start);
    let place = |id| rows.iter().position(|spec| spec.id == id).expect("on the page");
    assert_eq!(place(RowId::AccountLayout), place(RowId::AccountPicture) + 1);
    let spec = rows[place(RowId::AccountLayout)];
    assert_eq!((spec.key, spec.control), (Some(SettingKey::AccountLayout), Control::AccountLayouts));
    assert!(!Page::Start.keys().contains(&SettingKey::AccountLayout), "the page reset leaves it");
}

#[test]
fn seven_thumbnails_list_every_layout_once_with_its_own_name() {
    let tokens: Vec<AccountLayout> = LAYOUTS.iter().map(|(layout, _)| *layout).collect();
    let order = [
        AccountLayout::Compact,
        AccountLayout::Row,
        AccountLayout::TwoLines,
        AccountLayout::Stacked,
        AccountLayout::Notch,
        AccountLayout::InSearch,
        AccountLayout::Footer,
    ];
    assert_eq!(tokens, order);
    let english = Catalog::english();
    let names: Vec<&str> = LAYOUTS.iter().map(|(_, name)| english.text(*name)).collect();
    assert_eq!(names, ["Compact", "Row", "Two lines", "Stacked", "Notch", "In search", "At the foot"]);
    assert!(copy::ACCOUNT_LAYOUT_CHOICES.iter().all(|key| LAYOUTS.iter().any(|(_, name)| name == key)));
}

#[test]
fn choosing_a_thumbnail_writes_its_layout_at_once_and_the_chosen_one_writes_nothing() {
    let mut view = view_of(model_with(&ConfigFile::default()));
    let now = Instant::now();
    assert_eq!(chosen(&view.model), Some(0), "compact is the default");
    assert_eq!(view.activate(Target::Segment(RowId::AccountLayout, 0), now).action, SettingsAction::None);
    for (index, (layout, _)) in LAYOUTS.iter().enumerate().skip(1) {
        let outcome = view.activate(Target::Segment(RowId::AccountLayout, index), now);
        let (edits, label) = committed(outcome.action);
        assert_eq!(edits, vec![Edit::AccountLayout(*layout)]);
        let name = Catalog::english().text(LAYOUTS[index].1);
        assert_eq!(label, format!("Account layout to {name}"));
    }
}

#[test]
fn the_reset_glyph_takes_the_layout_key_back() {
    let mut view = view_of(model_with(&ConfigFile::default()));
    let action = view.activate(Target::Reset(RowId::AccountLayout), Instant::now()).action;
    assert!(matches!(action, SettingsAction::Reset { key: SettingKey::AccountLayout, .. }), "{action:?}");
}

#[test]
fn a_layout_config_ini_sets_shows_chosen_and_answers_nothing() {
    let model = locked_model();
    assert!(model.settings.is_locked(SettingKey::AccountLayout));
    assert_eq!(chosen(&model), Some(3), "stacked stays shown");
    let mut view = view_of(model);
    let now = Instant::now();
    assert_eq!(view.activate(Target::Segment(RowId::AccountLayout, 5), now).action, SettingsAction::None);
    let spec = page_rows(Page::Start).iter().find(|spec| spec.id == RowId::AccountLayout).copied().expect("a row");
    let text = super::content::row_text(&view.model, spec, None, (false, Page::Start, 0), Catalog::english());
    assert!(text.locked() && text.disabled() && text.help.contains("layout = stacked"), "{}", text.help);
}

#[test]
fn the_grid_is_one_tab_stop_and_the_arrows_walk_it() {
    let mut view = view_of(model_with(&ConfigFile::default()));
    let now = Instant::now();
    let stop = Some(Target::Segment(RowId::AccountLayout, 0));
    view.move_focus(true);
    assert_eq!(view.focus, stop, "the chosen cell");
    view.move_focus(true);
    assert_eq!(view.focus, stop, "the only stop");
    let (edits, _) = committed(view.on_key(press(StartKey::Right), now).action);
    assert_eq!(edits, vec![Edit::AccountLayout(AccountLayout::Row)]);
    assert_eq!(view.focus, Some(Target::Segment(RowId::AccountLayout, 1)));
    view.focus = Some(Target::Segment(RowId::AccountLayout, 3));
    let (edits, _) = committed(view.on_key(press(StartKey::Down), now).action);
    assert_eq!(edits, vec![Edit::AccountLayout(AccountLayout::Footer)]);
    view.focus = Some(Target::Segment(RowId::AccountLayout, 4));
    let (edits, _) = committed(view.on_key(StartKeyEvent::Character(' '), now).action);
    assert_eq!(edits, vec![Edit::AccountLayout(AccountLayout::Notch)]);
    view.focus = Some(Target::Segment(RowId::AccountLayout, 5));
    let (edits, _) = committed(view.on_key(press(StartKey::Enter), now).action);
    assert_eq!(edits, vec![Edit::AccountLayout(AccountLayout::InSearch)]);
}

#[test]
fn up_and_down_move_by_a_line_and_stop_at_the_grid_s_ends() {
    let moves = [(0, true, Some(4)), (1, true, Some(5)), (2, true, Some(6)), (3, true, Some(6))];
    for (index, down, expected) in moves {
        assert_eq!(neighbour(index, down), expected, "{index} down");
    }
    for (index, expected) in [(4, Some(0)), (5, Some(1)), (6, Some(2))] {
        assert_eq!(neighbour(index, false), expected, "{index} up");
    }
    assert_eq!([neighbour(0, false), neighbour(3, false), neighbour(4, true), neighbour(6, true)], [None; 4]);
}

#[test]
fn the_note_follows_the_main_screen_s_bar_and_the_notch_stays_choosable() {
    let mut model = model_on_screens(&ConfigFile::default(), 1);
    assert!(!main_bar_on_top(&model));
    let words = |text: &str, _: TextStyle| text.chars().count() as f32 * 7.0;
    let english = Catalog::english();
    let without = control_size(&model, 424.0, &words, english);
    model.screens[0].bar.edge = DockEdge::Top;
    assert!(main_bar_on_top(&model));
    let with = control_size(&model, 424.0, &words, english);
    assert!(with.height > without.height, "the note takes lines");
    assert!(with.forced_wide && with.width == 424.0);
    let mut view = view_of(model);
    let outcome = view.activate(Target::Segment(RowId::AccountLayout, 4), Instant::now());
    let (edits, _) = committed(outcome.action);
    assert_eq!(edits, vec![Edit::AccountLayout(AccountLayout::Notch)], "still choosable");
    let config = reload_config_file(Some(b"[account]\nlayout = notch\n")).expect("reads");
    let mut notch = model_on_screens(&config, 1);
    notch.screens[0].bar.edge = DockEdge::Top;
    assert_eq!(chosen(&notch), Some(4), "the bar never changes the choice");
}

#[test]
fn in_every_language_and_width_a_name_and_the_note_keep_to_two_lines_and_never_overflow_their_cell() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let mut model = model_on_screens(&ConfigFile::default(), 1);
    model.screens[0].bar.edge = DockEdge::Top;
    for tag in crate::locale::offered_languages().chain([crate::locale::PSEUDO_TAG]) {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for size in [geometry::SETTINGS_SIZE, geometry::SETTINGS_MINIMUM_SIZE] {
            let regions = geometry::Regions::of(size);
            let layout = lay_out(&LayoutInput {
                model: &model,
                page: Page::Start,
                search: None,
                column_left: regions.column_left,
                column_width: regions.column_width,
                confirming: None,
                sheet: None,
                note: None,
                recording: None,
                band_menu: false,
                screen: 0,
                measure: &measure,
                catalog,
            });
            let row = layout
                .blocks
                .iter()
                .find_map(|block| match block {
                    Block::Row(row) if row.spec.id == RowId::AccountLayout => Some(row),
                    _ => None,
                })
                .expect("the row is laid out");
            let cell = ((row.control.width() - 24.0) / 4.0).floor();
            let words = LAYOUTS.iter().map(|(_, name)| *name).chain([copy::ACCOUNT_LAYOUT_NO_TOP_BAR]);
            for key in words {
                let caption = |text: &str| measure(text, TextStyle::Caption);
                let lines = wrap(&caption, catalog.text(key), cell - 8.0);
                // The pseudo-locale stretches every word: it may take more lines.
                assert!(tag == crate::locale::PSEUDO_TAG || lines.len() <= 2, "{tag} {}: {lines:?}", key.key());
                assert!(
                    lines.iter().all(|line| caption(line) <= cell - 8.0),
                    "{tag} {} at {}: {lines:?} in {cell}",
                    key.key(),
                    size.width
                );
            }
        }
    }
}
