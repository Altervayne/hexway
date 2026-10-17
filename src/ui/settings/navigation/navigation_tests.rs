//! Back and Forward in the settings window, driven as a person drives them:
//! pages, doors, the rail's walk, search results, records, and Back's care
//! for a field, a confirm, a recording and a draft.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::ui::settings::SettingsView;
use crate::ui::settings::editor::EditorItem;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model_on_screens;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn view() -> SettingsView {
    let mut settings = model_on_screens(&Default::default(), 1);
    let item = |section: &str| EditorItem {
        section: section.to_owned(),
        name: section.to_owned(),
        line: String::new(),
        usable: true,
    };
    settings.editor.routines = vec![item("routine.r1"), item("routine.r2")];
    SettingsView::new(settings, BarStyle::Premium, Catalog::english())
}

fn click(view: &mut SettingsView, target: Target) -> SettingsAction {
    view.activate(target, Instant::now()).action
}

fn key(view: &mut SettingsView, key: StartKey, alt: bool) -> SettingsAction {
    let modifiers = StartModifiers {
        alt,
        ..StartModifiers::default()
    };
    let event = StartKeyEvent::Pressed {
        key,
        modifiers,
        repeat: false,
    };
    view.on_key(event, Instant::now()).action
}

fn type_text(view: &mut SettingsView, text: &str) {
    for character in text.chars() {
        view.on_key(StartKeyEvent::Character(character), Instant::now());
    }
}

#[test]
fn a_window_opened_on_a_page_has_no_back_until_the_person_moves() {
    let mut view = view();
    view.go_to(Page::Taskbar);
    assert_eq!(view.page, Page::Taskbar);
    assert!(!view.can_go_back(), "the page it opened on is the start of history");
    click(&mut view, Target::Nav(Page::Bar));
    assert!(view.can_go_back());
    view.go_back();
    assert_eq!(view.page, Page::Taskbar);
    assert!(!view.can_go_back());
    view.go_back();
    assert_eq!(view.page, Page::Taskbar, "Back at the start stays, and never closes the window");
}

#[test]
fn each_step_keeps_its_scroll_and_focus_and_forward_walks_them_again() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    // A press puts the focus on what it lands on, as the pointer does.
    view.focus = Some(Target::Button(RowId::QuickSettingsPage));
    click(&mut view, Target::Button(RowId::QuickSettingsPage));
    assert_eq!(view.page, Page::QuickSettings, "the door opens its page");
    view.scroll = 300.0;
    view.focus = Some(Target::Toggle(RowId::BluetoothGuard));
    view.go_back();
    assert_eq!((view.page, view.scroll), (Page::Bar, 0.0));
    assert_eq!(view.focus, Some(Target::Button(RowId::QuickSettingsPage)));
    view.go_forward();
    assert_eq!((view.page, view.scroll), (Page::QuickSettings, 300.0));
    assert_eq!(view.focus, Some(Target::Toggle(RowId::BluetoothGuard)));
    assert_eq!(key(&mut view, StartKey::Left, true), SettingsAction::None);
    assert_eq!(view.page, Page::Bar, "Alt+Left");
    key(&mut view, StartKey::Right, true);
    assert_eq!(view.page, Page::QuickSettings, "Alt+Right");
    click(&mut view, Target::Crumb(Page::Bar));
    assert_eq!(view.page, Page::Bar, "the header's parent is a step too");
}

#[test]
fn walking_the_rail_moves_through_subpages_as_one_step() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::QuickSettings));
    key(&mut view, StartKey::Down, false);
    assert_eq!(view.page, Page::Tray);
    key(&mut view, StartKey::Down, false);
    assert_eq!(view.page, Page::Start);
    view.go_back();
    assert_eq!(view.page, Page::QuickSettings, "the walk is one step");
    click(&mut view, Target::Nav(Page::Colours));
    key(&mut view, StartKey::Up, false);
    assert_eq!(view.page, Page::Appearance, "up from a subpage reaches its parent, never the first page by accident");
    key(&mut view, StartKey::Down, false);
    key(&mut view, StartKey::Down, false);
    assert_eq!(view.page, Page::StartButton);
}

#[test]
fn a_search_result_is_a_step_and_back_returns_to_its_query_with_it_focused() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    click(&mut view, Target::Search);
    type_text(&mut view, "bluetooth");
    let index = view.search_hits.iter().position(|hit| hit.spec.id == RowId::BluetoothGuard).expect("found");
    click(&mut view, Target::Result(index));
    assert_eq!(view.page, Page::QuickSettings);
    assert_eq!(view.focus, Some(Target::Toggle(RowId::BluetoothGuard)), "it lands on the row's control");
    view.go_back();
    assert_eq!(view.search.text(), "bluetooth");
    assert_eq!(view.focus, Some(Target::Result(index)));
    view.go_back();
    assert_eq!((view.page, view.search.text()), (Page::Bar, ""));
}

#[test]
fn back_on_results_never_opened_clears_them_and_stays_on_the_step_under_them() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    view.scroll = 120.0;
    click(&mut view, Target::Search);
    type_text(&mut view, "tray");
    assert!(view.can_go_back());
    view.go_back();
    assert_eq!((view.page, view.search.text(), view.scroll), (Page::Bar, "", 120.0));
    view.go_back();
    assert_eq!(view.page, Page::Appearance, "the history did not move before");
}

#[test]
fn a_revealed_row_s_result_lands_on_what_reveals_it_and_says_so() {
    let mut view = view();
    click(&mut view, Target::Search);
    type_text(&mut view, "reveal delay");
    let index = view.search_hits.iter().position(|hit| hit.spec.id == RowId::RevealDelay).expect("found while hidden");
    click(&mut view, Target::Result(index));
    assert_eq!(view.page, Page::Screens);
    assert!(matches!(view.focus, Some(Target::Segment(RowId::ScreenVisibility, _))));
    let said = view.status.as_ref().map(|status| status.words.render(Catalog::english())).expect("a line");
    assert_eq!(said, "Reveal delay: shows when Visibility is Pop out.");
    view.go_back();
    click(&mut view, Target::Search);
    type_text(&mut view, "not now");
    let index = view.search_hits.iter().position(|hit| hit.spec.id == RowId::NotNow).expect("a flow row is found");
    click(&mut view, Target::Result(index));
    assert_eq!((view.page, view.focus), (Page::Taskbar, Some(Target::Toggle(RowId::ReplaceTaskbar))));
}

#[test]
fn opening_a_record_is_a_step_and_a_record_gone_is_skipped() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Commands));
    click(&mut view, Target::Button(RowId::EditorItem(0)));
    click(&mut view, Target::Button(RowId::EditorItem(1)));
    assert_eq!(view.model.editor.view.selected.as_deref(), Some("routine.r2"));
    view.go_back();
    assert_eq!(view.model.editor.view.selected.as_deref(), Some("routine.r1"));
    view.go_back();
    assert_eq!(view.model.editor.view.selected, None, "the list, as it was");
    view.go_forward();
    view.go_forward();
    view.model.editor.routines.remove(0);
    view.go_back();
    assert_eq!(view.model.editor.view.selected, None, "the deleted record's step is skipped");
}

#[test]
fn back_applies_a_field_first_and_stays_when_it_is_refused() {
    let typed_then_back = |text: &str| {
        let mut view = view();
        click(&mut view, Target::Nav(Page::Bar));
        click(&mut view, Target::Nav(Page::Appearance));
        click(&mut view, Target::Field(RowId::CustomAccent));
        type_text(&mut view, text);
        let action = view.go_back().action;
        (view, action)
    };
    let (refused, _) = typed_then_back("not a colour");
    assert_eq!(refused.page, Page::Appearance, "a refusal stops Back");
    assert!(refused.note.is_some(), "and shows");
    let (applied, action) = typed_then_back("#3CC4D8");
    assert!(matches!(action, SettingsAction::Commit { .. }), "the value is applied: {action:?}");
    assert_eq!(applied.page, Page::Bar);
}

#[test]
fn back_cancels_a_confirm_stops_a_recording_and_keeps_a_draft() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    click(&mut view, Target::Button(RowId::ResetPage(Page::Bar)));
    assert!(view.confirm.is_some());
    assert_eq!(view.go_back().action, SettingsAction::None, "never confirmed");
    assert!(view.confirm.is_none());
    click(&mut view, Target::Nav(Page::Start));
    click(&mut view, Target::HotkeyChange(RowId::StartHotkey));
    assert!(view.capturing());
    assert_eq!(view.go_back().action, SettingsAction::CaptureEnded);
    assert!(!view.capturing());
    click(&mut view, Target::Nav(Page::Commands));
    click(&mut view, Target::Button(RowId::NewCommand));
    let draft = view.model.editor.view.draft;
    assert!(draft.is_some());
    click(&mut view, Target::Nav(Page::Hives));
    view.go_back();
    assert_eq!((view.page, view.model.editor.view.draft), (Page::Commands, draft));
}

#[test]
fn going_back_or_on_mid_drag_lets_go_and_writes_nothing() {
    use crate::render::LogicalPoint;
    use crate::ui::start::{CropDrag, StartButton, StartModifiers, StartPointerEvent};
    let release = |view: &mut SettingsView| {
        let event = StartPointerEvent::Released {
            position: LogicalPoint { x: 600.0, y: 300.0 },
            button: StartButton::Primary,
            modifiers: StartModifiers::default(),
        };
        view.on_pointer(event, Instant::now()).action
    };
    let mut view = view();
    click(&mut view, Target::Nav(Page::Start));
    view.band_drag = Some(crate::ui::settings::band_list::BandDrag { from: 0, pressed_y: 300.0, y: 500.0, lifted: true });
    key(&mut view, StartKey::Left, true);
    assert!(view.band_drag.is_none(), "the chip is let go");
    assert_eq!(release(&mut view), SettingsAction::None, "and its release moves nothing");
    click(&mut view, Target::Nav(Page::Colours));
    let seed = crate::ui::settings::colours::Seed::Accent;
    view.colours.drag = Some(crate::ui::settings::colours::SeedDrag { seed, channel: 0, values: [0.5, 0.5, 0.5] });
    assert_eq!(view.go_back().action, SettingsAction::PreviewSeed(None), "the colours as they are come back");
    assert_eq!(release(&mut view), SettingsAction::None, "nothing is committed");
    click(&mut view, Target::Nav(Page::StartButton));
    view.colours.start_button.drag = Some(CropDrag::Zoom);
    view.colours.start_button.draft = Some(((40, 40), 120));
    click(&mut view, Target::Nav(Page::Bar));
    assert!(view.colours.start_button.drag.is_none());
    assert_eq!(release(&mut view), SettingsAction::None);
    view.pressed = Some(Target::Scrollbar);
    key(&mut view, StartKey::Down, false);
    view.focus = Some(Target::Nav(Page::Bar));
    key(&mut view, StartKey::Down, false);
    assert_eq!(view.pressed, None, "the scroll thumb is let go too");
}
