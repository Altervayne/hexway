//! The installer window's keys and confirms, without drawing: Enter acts on
//! the page's primary, Esc on its way out; a confirm opens on its safe
//! answer, Enter there backs out, and the answer that acts needs the focus
//! and the arming; Cancel asks only while a run can stop; a new page starts
//! with nothing asking.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::InstallerView;
use super::model::{InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram, ProgressStep, RunProgress};
use super::target::{CheckId, InstallerAction, Target};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn view(flow: InstallerFlow, page: InstallerPage) -> InstallerView {
    let program = if flow == InstallerFlow::Uninstall { InstallerProgram::Uninstaller } else { InstallerProgram::Setup };
    let facts = InstallerFacts { version: "1.0.0".to_owned(), ..InstallerFacts::default() };
    let model = InstallerModel { program, flow, page, facts };
    InstallerView::new(model, Catalog::english(), BarStyle::Premium, Duration::from_millis(500))
}

fn running(index: usize) -> InstallerPage {
    let steps = vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Shortcuts];
    InstallerPage::Progress(RunProgress { steps, index, fraction: 0.0, lock_from: 2, failure: None })
}

fn key(key: StartKey) -> StartKeyEvent {
    StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false }
}

fn shift_tab() -> StartKeyEvent {
    StartKeyEvent::Pressed { key: StartKey::Tab, modifiers: StartModifiers { shift: true, ..StartModifiers::default() }, repeat: false }
}

#[test]
fn enter_runs_the_primary_and_esc_takes_the_way_out() {
    let now = Instant::now();
    let mut first = view(InstallerFlow::Install, InstallerPage::First);
    let begun = first.on_key(key(StartKey::Enter), now);
    assert_eq!(begun.action, InstallerAction::Begin { start_with_windows: false, start_menu: true, desktop: false, modules: 0, delete_history: false, look_for_updates: Some(true) });
    let repeated = first.on_key(StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: StartModifiers::default(), repeat: true }, now);
    assert_eq!(repeated.action, InstallerAction::None, "a held Enter acts once");
    assert_eq!(first.on_key(key(StartKey::Escape), now).action, InstallerAction::Leave);
    assert_eq!(first.on_close_box(now).action, InstallerAction::Leave, "the close box is Esc");
}

#[test]
fn stopping_a_run_asks_first_on_the_safe_answer_and_enter_keeps_going() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(1));
    run.on_key(key(StartKey::Escape), now);
    assert!(run.asks_to_stop(), "Esc presses Cancel, which asks");
    assert_eq!(run.focus, Some(Target::ConfirmNo));
    assert!(run.focus_visible, "the ring shows where Enter goes");
    let kept = run.on_key(key(StartKey::Enter), now + Duration::from_secs(1));
    assert_eq!(kept.action, InstallerAction::None);
    assert!(!run.asks_to_stop(), "Enter on the safe answer keeps installing");
    assert_eq!(run.focus, Some(Target::Button(super::target::ButtonId::Cancel)));
}

#[test]
fn the_answer_that_stops_needs_the_focus_and_the_arming() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(0));
    run.on_key(key(StartKey::Escape), now);
    run.on_key(shift_tab(), now);
    assert_eq!(run.focus, Some(Target::ConfirmYes), "Tab walks only the two answers");
    let early = run.on_key(key(StartKey::Enter), now + Duration::from_millis(100));
    assert_eq!(early.action, InstallerAction::None, "not armed yet");
    run.on_key(StartKeyEvent::Released(StartKey::Enter), now + Duration::from_millis(150));
    let stopped = run.on_key(key(StartKey::Enter), now + Duration::from_millis(400));
    assert_eq!(stopped.action, InstallerAction::Stop);
    assert!(!run.asks_to_stop());
}

#[test]
fn past_the_commit_point_cancel_neither_asks_nor_stops() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(2));
    assert_eq!(run.on_key(key(StartKey::Escape), now).action, InstallerAction::None);
    assert_eq!(run.on_close_box(now).action, InstallerAction::None);
    assert!(!run.asks_to_stop());
}

#[test]
fn a_cancel_the_commit_point_disables_is_never_pressed_by_a_key() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(1));
    run.on_key(key(StartKey::Escape), now);
    run.on_key(key(StartKey::Enter), now + Duration::from_secs(1));
    assert_eq!(run.focus, Some(Target::Button(super::target::ButtonId::Cancel)));
    let mut model = run.model.clone();
    model.page = running(2);
    run.set_model(model);
    assert!(run.focus.is_none() && !run.focus_visible, "the focus leaves a disabled button");
    assert_eq!(run.on_key(key(StartKey::Enter), now + Duration::from_secs(2)).action, InstallerAction::None);
    assert!(!run.asks_to_stop());
    run.focus = Some(Target::Button(super::target::ButtonId::Cancel));
    run.focus_visible = true;
    run.on_key(StartKeyEvent::Character(' '), now + Duration::from_secs(3));
    assert!(!run.asks_to_stop(), "Space on a disabled button does nothing");
}

#[test]
fn a_confirm_whose_button_the_page_disables_closes() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(1));
    run.on_key(key(StartKey::Escape), now);
    let mut model = run.model.clone();
    model.page = running(2);
    run.set_model(model);
    assert!(!run.asks_to_stop());
}

#[test]
fn removing_the_settings_asks_and_backing_out_unticks_the_box() {
    let now = Instant::now();
    let mut uninstall = view(InstallerFlow::Uninstall, InstallerPage::First);
    assert_eq!(
        uninstall.on_key(key(StartKey::Enter), now).action,
        InstallerAction::Uninstall { remove_settings: false },
        "keeping the settings acts at once"
    );
    uninstall.choices.remove_settings = true;
    uninstall.choices.sheet = true;
    assert_eq!(uninstall.on_key(key(StartKey::Enter), now).action, InstallerAction::None, "it asks");
    assert!(uninstall.confirm.is_some());
    uninstall.on_key(key(StartKey::Escape), now);
    assert!(uninstall.confirm.is_none());
    assert!(!uninstall.choices.remove_settings && !uninstall.choices.sheet);
    assert_eq!(uninstall.focus, Some(Target::Check(super::target::CheckId::RemoveSettings)));
}

#[test]
fn a_new_page_starts_with_nothing_asking_and_the_same_page_keeps_its_place() {
    let now = Instant::now();
    let mut run = view(InstallerFlow::Install, running(0));
    run.on_key(key(StartKey::Escape), now);
    let mut model = run.model.clone();
    model.page = running(1);
    run.set_model(model.clone());
    assert!(run.asks_to_stop(), "a step further on is the same page");
    model.page = InstallerPage::Finish(Default::default());
    run.set_model(model);
    assert!(!run.asks_to_stop() && run.focus.is_none());
    assert!(run.choices.open_now, "a fresh install opens Hexway at the end");
}

#[test]
fn a_confirm_a_click_opens_arms_after_the_double_click_time() {
    let now = Instant::now();
    let mut older = view(InstallerFlow::Older, InstallerPage::First);
    let via = super::input::Via { pointer: true, enter: false, began: now };
    older.press_button(super::target::ButtonId::Anyway, via);
    assert!(older.wake_at().is_some());
    older.focus = Some(Target::ConfirmYes);
    older.focus_visible = true;
    let early = older.on_key(key(StartKey::Enter), now + Duration::from_millis(400));
    assert_eq!(early.action, InstallerAction::None, "a keyboard's 300 ms is not enough after a click");
    older.on_key(StartKeyEvent::Released(StartKey::Enter), now + Duration::from_millis(450));
    let accepted = older.on_key(key(StartKey::Enter), now + Duration::from_millis(600));
    assert_eq!(accepted.action, InstallerAction::Begin { start_with_windows: false, start_menu: false, desktop: false, modules: 0, delete_history: false, look_for_updates: None });
}

#[test]
fn the_folder_buttons_ask_for_the_picker_and_the_default() {
    let now = Instant::now();
    let mut first = view(InstallerFlow::Install, InstallerPage::First);
    let via = super::input::Via { pointer: false, enter: false, began: now };
    first.hits.push((crate::render::LogicalRect::default(), Target::ChangeFolder));
    first.hits.push((crate::render::LogicalRect::default(), Target::DefaultFolder));
    let change = first.activate(Target::ChangeFolder, via);
    assert_eq!(change.action, InstallerAction::ChangeFolder { title: "Choose where to install Hexway".to_owned() });
    assert_eq!(first.activate(Target::DefaultFolder, via).action, InstallerAction::DefaultFolder);
    assert_eq!(first.focus, Some(Target::ChangeFolder), "the button that goes hands the focus to Change...");
}

#[test]
fn a_shortcut_box_toggles_into_what_begin_carries() {
    let now = Instant::now();
    let mut first = view(InstallerFlow::Install, InstallerPage::First);
    let via = super::input::Via { pointer: false, enter: false, began: now };
    for check in [CheckId::StartMenu, CheckId::Desktop, CheckId::LookForUpdates] {
        first.hits.push((crate::render::LogicalRect::default(), Target::Check(check)));
        first.activate(Target::Check(check), via);
    }
    let begun = first.on_key(key(StartKey::Enter), now);
    assert_eq!(begun.action, InstallerAction::Begin { start_with_windows: false, start_menu: false, desktop: true, modules: 0, delete_history: false, look_for_updates: Some(false) });
}
