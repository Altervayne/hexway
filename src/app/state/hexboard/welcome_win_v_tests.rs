//! The welcome's yes with Win+V: one save, the chord Hexboard's only once the
//! file holds it, and nothing of either where it does not.

use super::answer_save::answer_saved;
use super::watch_host::HexboardSide;
use crate::app::module_presence::{InstalledModules, RecordHealth};
use crate::app::quit_bound::StopBudget;
use crate::app::standalone::AppRole;
use crate::app::state::hexpick_files::SideSaved;
use crate::app::state::settings_window::SettingsApp;
use crate::config::scratch::ScratchDirectory;
use crate::config::{HexboardKey, HexboardSettings, ModuleSet, SettingsPaths, StoreOperation, operations_by_file};
use crate::ui::copy::{BOARD_TITLE, Phrase};
use std::os::windows::fs::OpenOptionsExt;
use std::time::Instant;

fn side(health: RecordHealth) -> HexboardSide {
    HexboardSide::starting(AppRole::Hexway, InstalledModules { set: ModuleSet::ALL, health })
}

/// What a yes with `ticked` writes, where the file has `chosen`.
fn agreed(side: &mut HexboardSide, ticked: bool, chosen: Option<bool>) -> Vec<StoreOperation> {
    let mut said = side.answer(true);
    said.extend(side.choose_win_v(ticked, chosen));
    said
}

fn started(scratch: &ScratchDirectory) -> SettingsApp {
    let paths = SettingsPaths { settings_file: scratch.path.join("settings.ini"), backup_directory: Some(scratch.path.join("backups")) };
    let mut app = SettingsApp::default();
    app.load_sides([None, None, None, Some(paths)]);
    app
}

fn quit(mut app: SettingsApp) {
    app.signal_side_writers();
    app.finish_side_writers(&mut StopBudget::starting(Instant::now(), None));
}

/// Give a yes with the tick to `app` and `side`.
fn say_yes(app: &mut SettingsApp, side: &mut HexboardSide) {
    let said = operations_by_file(agreed(side, true, app.hexboard.win_v_chosen()));
    assert_eq!(said.len(), 1, "one file, one save, one step to undo");
    app.commit_parts(&Phrase::new(BOARD_TITLE), said, None, &|| {});
}

#[test]
fn the_yes_writes_the_choice_beside_the_answer_unless_the_file_has_it() {
    let answer = [HexboardKey::Capture.operation("true"), HexboardKey::Answered.operation("true")];
    let with = |win_v: &str| [&answer[..], &[HexboardKey::WinV.operation(win_v)]].concat();
    for (ticked, chosen, written) in [
        (true, None, with("true")),
        (false, None, with("false")),
        (false, Some(true), with("false")),
        (true, Some(false), with("true")),
        (true, Some(true), answer.to_vec()),
        (false, Some(false), answer.to_vec()),
    ] {
        assert_eq!(agreed(&mut side(RecordHealth::Read), ticked, chosen), written, "{ticked} {chosen:?}");
    }
    let no = side(RecordHealth::Read).answer(false);
    assert!(!no.iter().any(|operation| operation.subject() == HexboardKey::WinV.operation("true").subject()), "a no says nothing of it");
    assert!(side(RecordHealth::Read).answers_in_file());
    assert!(!side(RecordHealth::NoInstall).answers_in_file(), "a copy's answer is written nowhere, so it is not offered");
}

#[test]
fn win_v_changes_hands_only_once_the_file_holds_the_yes() {
    let on = HexboardSettings { win_v: true, ..HexboardSettings::default() };
    let mut side = side(RecordHealth::Read);
    assert!(!side.wants_win_v(&HexboardSettings::default(), true), "never while the welcome shows");
    agreed(&mut side, true, None);
    assert!(!side.wants_win_v(&on, true), "on its way");
    side.answer(false);
    assert!(!side.wants_win_v(&on, true), "nor by a second answer while the first is not saved");
    side.answer_owed = None;
    assert!(side.wants_win_v(&on, true));
    agreed(&mut side, false, None);
    assert!(side.wants_win_v(&on, true), "a yes that takes nothing holds nothing back");
    let settled = include_str!("answer_save.rs").split_once("SideSaved::Saved => {").expect("the saved arm").1;
    assert!(settled.split_once("SideSaved::OnItsWay").expect("the next").0.contains("self.hand_over_win_v();"));
}

#[test]
fn one_save_holds_the_yes_and_win_v_and_one_that_fails_holds_neither() {
    let scratch = ScratchDirectory::new("welcome_win_v");
    let mut app = started(&scratch);
    assert_eq!(app.hexboard.win_v_chosen(), None);
    let lock = scratch.path.join("settings.ini.lock");
    let locked = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock).expect("locked");
    say_yes(&mut app, &mut side(RecordHealth::Read));
    quit(app);
    drop(locked);

    let mut app = started(&scratch);
    let read = app.hexboard.board_settings();
    assert_eq!((read.capture, read.answered, app.hexboard.win_v_chosen()), (false, false, None));
    say_yes(&mut app, &mut side(RecordHealth::Read));
    quit(app);
    let app = started(&scratch);
    assert!(app.hexboard.board_settings().says_yes() && app.hexboard.win_v_chosen() == Some(true));
    assert_eq!(answer_saved(&app.hexboard, None), SideSaved::Saved);
    quit(app);
}
