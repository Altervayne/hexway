//! Hexboard's page: the switch asks the panel's question before it says yes,
//! the pause by its length, the choices written to Hexboard's file, the apps
//! left out and those open now, and what is stored.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{BoardAction, BoardRow};
use crate::config::{BarStyle, Exclusion, HexboardKey, StoreOperation, exclusion_removal};
use crate::hexboard::AskedLimits;
use crate::locale::Catalog;
use crate::ui::copy::{BOARD_NOT_NOW, BOARD_SETUP_UNFINISHED, BOARD_WELCOME};
use crate::ui::hexboard::BoardPause;
use crate::ui::settings::content::{RowText, row_text};
use crate::ui::settings::editor::WindowChoice;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::{revealer, row_shown};
use crate::ui::settings::rows::{RowId, spec_of};
use crate::ui::settings::target::Target;
use crate::ui::settings::{BoardFacts, SettingsModel, SettingsView, copy, test_model};

/// Past the wait before a confirm takes a click.
const ARMED: Duration = Duration::from_secs(2);

fn model_with(change: impl FnOnce(&mut BoardFacts)) -> SettingsModel {
    let mut model = test_model::model();
    change(&mut model.screen_tools.board);
    model
}

fn view_of(model: SettingsModel) -> SettingsView {
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

fn act(view: &mut SettingsView, target: Target) -> SettingsAction {
    view.activate(target, Instant::now()).action
}

fn words(model: &SettingsModel, row: BoardRow, catalog: &Catalog) -> RowText {
    row_text(model, spec_of(RowId::Board(row)).expect("a row"), None, (false, Page::Hexboard, 0), catalog)
}

fn change(action: SettingsAction) -> StoreOperation {
    match action {
        SettingsAction::ScreenTool { operation, .. } => operation,
        other => panic!("{other:?}"),
    }
}

fn app(name: &str, process: &str) -> WindowChoice {
    WindowChoice {
        title: String::new(),
        app_name: name.to_owned(),
        process: process.to_owned(),
        app_user_model_id: None,
        explorer_folder: None,
        window: 0,
        process_id: 0,
    }
}

fn kept_out(process: &str, name: Option<&str>) -> Exclusion {
    Exclusion { id: "a".to_owned(), process: process.to_owned(), name: name.map(str::to_owned) }
}

#[test]
fn turning_it_on_asks_the_panel_s_question_and_only_its_yes_is_a_yes() {
    let keep = RowId::Board(BoardRow::Keep);
    let mut view = view_of(model_with(|_| {}));
    assert_eq!(act(&mut view, Target::Toggle(keep)), SettingsAction::None, "it asks first");
    assert!(view.confirms(keep));
    assert_eq!(view.focus, Some(Target::ConfirmNo(keep)), "on the answer that records nothing");
    assert_eq!(act(&mut view, Target::ConfirmYes(keep)), SettingsAction::None, "not armed yet");
    assert_eq!(act(&mut view, Target::ConfirmNo(keep)), SettingsAction::None, "a no changes nothing");
    assert!(!view.confirms(keep));

    act(&mut view, Target::Toggle(keep));
    let yes = view.activate(Target::ConfirmYes(keep), Instant::now() + ARMED).action;
    assert_eq!(yes, SettingsAction::Board(BoardAction::Keep(true)));
    for catalog in [Catalog::english(), Catalog::bundled("fr").expect("bundled")] {
        assert!(!catalog.text(BOARD_WELCOME).is_empty() && !catalog.text(BOARD_NOT_NOW).is_empty());
    }
}

#[test]
fn turning_it_off_acts_at_once_and_an_unfinished_setup_holds_the_switch() {
    let keep = Target::Toggle(RowId::Board(BoardRow::Keep));
    let mut on = view_of(model_with(|facts| facts.keeps = true));
    assert_eq!(act(&mut on, keep), SettingsAction::Board(BoardAction::Keep(false)));
    let held = model_with(|facts| facts.setup_unfinished = true);
    let text = words(&held, BoardRow::Keep, Catalog::english());
    assert!(text.disabled() && text.help == Catalog::english().text(BOARD_SETUP_UNFINISHED));
}

#[test]
fn the_pause_waits_while_nothing_is_kept_and_a_length_starts_over() {
    let pause = RowId::Board(BoardRow::Pause);
    let off = words(&model_with(|_| {}), BoardRow::Pause, Catalog::english());
    assert!(off.disabled() && off.help == Catalog::english().text(copy::BOARD_PAUSE_WAITS));

    let mut running = view_of(model_with(|facts| facts.keeps = true));
    assert_eq!(running.chosen(pause), Some(0));
    assert_eq!(act(&mut running, Target::Segment(pause, 0)), SettingsAction::None, "not paused already");
    for (index, length) in [(1, BoardPause::HalfHour), (2, BoardPause::Hour), (3, BoardPause::UntilResumed)] {
        assert_eq!(act(&mut running, Target::Segment(pause, index)), SettingsAction::Board(BoardAction::Pause(Some(length))));
    }

    let paused = model_with(|facts| {
        facts.keeps = true;
        facts.paused = Some((BoardPause::Hour, "Paused until 14:30".to_owned()));
    });
    assert_eq!(words(&paused, BoardRow::Pause, Catalog::english()).help, "Paused until 14:30");
    let mut paused = view_of(paused);
    assert_eq!(paused.chosen(pause), Some(2));
    assert_eq!(act(&mut paused, Target::Segment(pause, 2)), SettingsAction::Board(BoardAction::Pause(Some(BoardPause::Hour))));
    assert_eq!(act(&mut paused, Target::Segment(pause, 0)), SettingsAction::Board(BoardAction::Pause(None)));
}

#[test]
fn a_choice_or_a_switch_writes_its_key_in_hexboard_s_file() {
    let mut view = view_of(model_with(|_| {}));
    for (row, index, operation) in [
        (BoardRow::Opens, 1, HexboardKey::ClipboardHistory.operation("windows")),
        (BoardRow::Items, 0, HexboardKey::MaxItems.operation("20")),
        (BoardRow::Age, 4, HexboardKey::MaxAgeDays.operation("0")),
        (BoardRow::Previews, 1, HexboardKey::HidePreviews.operation("always")),
    ] {
        assert_eq!(change(act(&mut view, Target::Segment(RowId::Board(row), index))), operation, "{row:?}");
    }
    for (row, key) in
        [(BoardRow::Images, HexboardKey::KeepImages), (BoardRow::Files, HexboardKey::KeepFiles), (BoardRow::Formatting, HexboardKey::KeepRich)]
    {
        assert_eq!(change(act(&mut view, Target::Toggle(RowId::Board(row)))), key.operation("false"), "{row:?}");
    }
}

#[test]
fn every_choice_reads_back_from_the_defaults() {
    let view = view_of(model_with(|_| {}));
    for row in [BoardRow::Opens, BoardRow::Items, BoardRow::Age, BoardRow::Pause, BoardRow::Previews] {
        assert!(view.chosen(RowId::Board(row)).is_some(), "{row:?} shows what is in force");
    }
}

#[test]
fn windows_own_history_shows_its_state_and_the_way_to_its_page() {
    let shows = |on: bool, row| row_shown(&model_with(|facts| facts.windows_history = on), Page::Hexboard, 0, RowId::Board(row));
    assert!(shows(true, BoardRow::WindowsOn) && !shows(true, BoardRow::WindowsOff));
    assert!(!shows(false, BoardRow::WindowsOn) && shows(false, BoardRow::WindowsOff));
    let mut view = view_of(model_with(|facts| facts.windows_history = true));
    let opened = act(&mut view, Target::Button(RowId::Board(BoardRow::WindowsOn)));
    assert_eq!(opened, SettingsAction::OpenWindowsPage("ms-settings:clipboard"));
}

#[test]
fn an_app_is_added_from_those_open_once_each_and_taken_off_the_list() {
    let mut model = model_with(|facts| facts.exclusions = vec![kept_out("Vault.exe", Some("Vault")), kept_out("raw.exe", None)]);
    model.editor.windows = vec![app("Notes", "notes.exe"), app("Vault", "vault.EXE"), app("Notes", "Notes.exe"), app("", "")];
    let mut view = view_of(model);
    let open = RowId::Board(BoardRow::OpenApps);
    let revealed_by = |view: &SettingsView| revealer(&view.model, 0, open).map(|by| by.row);
    assert_eq!(revealed_by(&view), Some(RowId::Board(BoardRow::AddApp)), "hidden until asked for");
    act(&mut view, Target::Button(RowId::Board(BoardRow::AddApp)));
    assert_eq!(revealed_by(&view), None);
    let fresh = view.model.clone();
    let mut told = fresh.clone();
    told.screen_tools.board.adding = false;
    view.set_model(told);
    assert!(view.model.screen_tools.board.adding, "a fresh model keeps it open");

    let (lines, _) = super::lines(&fresh, open, Catalog::english()).expect("a list");
    assert_eq!(lines, [("Notes".to_owned(), "notes.exe".to_owned(), "Add")]);
    let added = act(&mut view, Target::Line(open, 0));
    assert_eq!(added, SettingsAction::Board(BoardAction::LeaveOut { program: "notes.exe".to_owned(), app: "Notes".to_owned() }));

    let (lines, none) = super::lines(&fresh, RowId::Board(BoardRow::Apps), Catalog::english()).expect("a list");
    assert_eq!(lines[1], ("raw.exe".to_owned(), "raw.exe".to_owned(), "Remove"));
    assert_eq!(none, "No app is left out.");
    let removed = change(act(&mut view, Target::Line(RowId::Board(BoardRow::Apps), 0)));
    assert_eq!(removed, exclusion_removal(&fresh.screen_tools.board.exclusions[0]));
}

#[test]
fn the_limit_that_was_lowered_says_how_many_items_go_and_when() {
    let past = |items, age, total| model_with(|facts| facts.past_limits = Some((280, AskedLimits { items, age, total })));
    let help = |model: &SettingsModel, row| words(model, row, Catalog::english()).help;
    const SAID: &str = "280 items go once you agree in Hexboard.";
    let quiet = model_with(|_| {});
    for (model, items, age) in [(past(true, false, false), true, false), (past(false, true, false), false, true), (past(false, false, true), true, false)] {
        for (row, asks) in [(BoardRow::Items, items), (BoardRow::Age, age)] {
            let said = help(&model, row);
            assert_eq!(said == SAID, asks, "{said}");
            assert!(asks || said == help(&quiet, row));
        }
    }
}

#[test]
fn what_is_stored_is_told_and_cleared_after_a_question() {
    let clear = RowId::Board(BoardRow::Clear);
    for (stored, said) in [(None, "Not read yet."), (Some((0, 0)), "Nothing stored.")] {
        let text = words(&model_with(|facts| facts.stored = stored), BoardRow::Clear, Catalog::english());
        assert!(text.disabled() && text.help == said, "{:?}", text.help);
    }
    let model = model_with(|facts| facts.stored = Some((142, 38 << 20)));
    for (tag, said) in [("en", "142 items, 38 MB."), ("fr", "142 \u{e9}l\u{e9}ments, 38 Mo.")] {
        let help = words(&model, BoardRow::Clear, Catalog::bundled(tag).expect("bundled")).help;
        assert_eq!(help.replace(['\u{a0}', '\u{202f}'], " "), said);
    }
    let mut view = view_of(model);
    assert_eq!(act(&mut view, Target::Button(clear)), SettingsAction::None);
    let yes = view.activate(Target::ConfirmYes(clear), Instant::now() + ARMED).action;
    assert_eq!(yes, SettingsAction::Board(BoardAction::Clear));
}
