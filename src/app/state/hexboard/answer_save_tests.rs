//! A no that Hexboard's file does not take: it is known not to be saved, the
//! next start reads the old yes and finds itself paused, and the panel, the
//! page or the status line says so.

use super::answer_save::{OwedAnswer, answer_saved, left_for_next_start, unsaved_answer_words, unsaved_words};
use super::pause_run::TimedPause;
use super::watch_host::HexboardSide;
use crate::app::quit_bound::StopBudget;
use crate::app::state::hexpick_files::SideSaved;
use crate::app::state::settings_window::SettingsApp;
use crate::config::scratch::ScratchDirectory;
use crate::config::{
    HexboardKey, HexboardStateChange, HexpickDisk, Pause, SettingsPaths, load_hexboard_state, operations_by_file, save_hexboard_state,
};
use crate::locale::Catalog;
use crate::ui::copy::{BOARD_TITLE, Phrase};
use std::os::windows::fs::OpenOptionsExt;
use std::time::Instant;

/// The sides over scratch files, as a start reads them.
fn started(scratch: &ScratchDirectory) -> SettingsApp {
    let paths = |folder: &str| SettingsPaths {
        settings_file: scratch.path.join(folder).join("settings.ini"),
        backup_directory: Some(scratch.path.join(folder).join("backups")),
    };
    let mut app = SettingsApp::default();
    app.load_sides(["Hexpick", "Hexspan", "Hexsnap", "Hexboard"].map(|folder| Some(paths(folder))));
    app
}

/// The person answered `yes`: what is owed, handed to the file's writer.
fn answered(app: &mut SettingsApp, yes: bool) -> OwedAnswer {
    let said = [HexboardKey::Capture.operation(&yes.to_string()), HexboardKey::Answered.operation("true")].to_vec();
    app.commit_parts(&Phrase::new(BOARD_TITLE), operations_by_file(said), None, &|| {});
    assert_eq!(app.hexboard.board_settings().says_yes(), yes, "it holds at once");
    OwedAnswer::new(yes)
}

/// End the writers, which save what they hold.
fn quit(app: &mut SettingsApp) {
    app.signal_side_writers();
    app.finish_side_writers(&mut StopBudget::starting(Instant::now(), None));
}

#[test]
fn a_no_with_the_file_locked_leaves_the_next_start_paused_and_a_saved_one_leaves_nothing() {
    let scratch = ScratchDirectory::new("board_off_locked");
    let mut app = started(&scratch);
    let yes = answered(&mut app, true);
    quit(&mut app);
    assert_eq!(left_for_next_start(Some(yes), &mut app.hexboard), None);
    app.hexboard.take_last_saves();
    assert_eq!(answer_saved(&app.hexboard, None), SideSaved::Saved);

    let mut app = started(&scratch);
    assert!(app.hexboard.board_settings().says_yes());
    // As another program that writes the file holds its lock.
    let lock = scratch.path.join("Hexboard").join("settings.ini.lock");
    let locked = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock).expect("locked");
    let no = answered(&mut app, false);
    quit(&mut app);
    let left = left_for_next_start(Some(no), &mut app.hexboard);
    assert_eq!(left, Some(HexboardStateChange::Pause(Pause::On)));
    drop(locked);
    let state = scratch.path.join("Hexboard").join("state.ini");
    save_hexboard_state(&state, left.expect("paused")).expect("saved");

    let app = started(&scratch);
    assert!(app.hexboard.board_settings().says_yes(), "the file still says to record");
    let now = super::moment();
    let mut side = HexboardSide::default();
    side.take_read_pause(load_hexboard_state(Some(&state)).paused, now);
    assert!(side.is_paused(now) && side.paused_words(now).is_some(), "and nothing is recorded until the person resumes");
    assert_eq!(side.timed_pause, None::<TimedPause>, "however long that takes");
}

#[test]
fn a_no_the_file_takes_after_all_leaves_no_pause() {
    let scratch = ScratchDirectory::new("board_off_saved");
    let mut app = started(&scratch);
    answered(&mut app, true);
    let no = answered(&mut app, false);
    assert_ne!(answer_saved(&app.hexboard, None), SideSaved::Unsaved);
    quit(&mut app);
    assert_eq!(left_for_next_start(Some(no), &mut app.hexboard), None);
    assert!(!started(&scratch).hexboard.board_settings().says_yes());
}

#[test]
fn a_file_without_its_header_takes_no_answer_and_every_place_names_the_cause() {
    let scratch = ScratchDirectory::new("board_lost_header");
    let folder = scratch.path.join("Hexboard");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("settings.ini"), b"[history]\r\ncapture = true\r\n").expect("written");
    let mut app = started(&scratch);
    answered(&mut app, false);
    assert_eq!(answer_saved(&app.hexboard, None), SideSaved::Unsaved);
    assert!(app.hexboard.lost_header());
    quit(&mut app);
    assert_eq!(std::fs::read(folder.join("settings.ini")).expect("read"), b"[history]\r\ncapture = true\r\n", "left as it is");
    // The line put back by hand, the next look at the file takes the answer.
    std::fs::write(folder.join("settings.ini"), b"[hexboard]\r\n[history]\r\ncapture = true\r\n").expect("mended");
    assert!(matches!(app.hexboard.read_again(), Some(HexpickDisk::Reloaded(commit)) if commit.refused.is_none() && commit.snapshot.is_some()));
    assert!(!app.hexboard.lost_header() && !app.hexboard.board_settings().says_yes());
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let said = unsaved_words(true).into_iter().chain([true, false].map(|yes| unsaved_answer_words(yes, true)));
        for words in said {
            assert!(catalog.text(words).contains("[hexboard]"), "{tag}: {}", catalog.text(words));
        }
        let other = unsaved_words(false).into_iter().chain([true, false].map(|yes| unsaved_answer_words(yes, false)));
        assert!(other.into_iter().all(|words| !catalog.text(words).contains('[')), "{tag}: any other cause as before");
    }
}

/// The body of `name` in `source`.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    source.split_once(&format!("fn {name}(")).expect("defined").1.split_once("\n    }\n").expect("closed").0
}

#[test]
fn an_answer_the_file_does_not_hold_is_said_wherever_the_person_is() {
    let source = include_str!("answer_save.rs");
    let mut said = body(source, "say_answer_unsaved");
    for place in ["if self.board_open() {", "self.say_on_board(", "self.say_on_page(", "unsaved_answer_words(yes, lost_header)", "note_failed_line("] {
        said = said.split_once(place).unwrap_or_else(|| panic!("{place} in its place")).1;
    }
    assert!(body(source, "settle_answer").contains("self.say_answer_unsaved(owed.yes);"));
    for (source, name, call) in [
        (include_str!("panel_open.rs"), "answer_keeping", "self.settle_new_answer();"),
        (include_str!("../hexpick_files/outcomes.rs"), "take_side_outcomes", "self.settle_answer(given_up);"),
        (include_str!("mod.rs"), "end_hexboard_for_quit", "self.save_owed_answer();"),
    ] {
        assert!(body(source, name).contains(call), "{name}");
    }
    // The panel closes before a "Not now" is settled, so it is not said in there.
    let declined = body(include_str!("panel_open.rs"), "decline_keeping");
    assert!(declined.find("self.close_status_flyout(true);") < declined.find("self.stop_keeping();"));
    let drop = include_str!("../quit_stops.rs");
    let order = ["self.settings_app.signal_side_writers();", "self.settings_app.finish_side_writers(", "self.pause_unsaved_off();"];
    assert!(order.map(|step| drop.find(step).expect("there")).is_sorted());
}
