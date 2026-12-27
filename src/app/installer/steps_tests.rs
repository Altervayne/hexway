//! The install's order against hands that only record: the folder checked
//! and made first, staging before any quit, the save point after it, the
//! swap as the commit point, every failure before it putting everything
//! back and opening the old Hexway again, every failure after it putting the
//! old program back, a shortcut that fails undoing nothing, and the
//! person's answers to a failure.

// -- Crate Imports --
use super::steps::{Answer, QuitAnswer, RunEnd, StageFailure, SwapFailure, run_install};
use super::steps_harness::{Recorder, fresh, update};
use crate::ui::{
    FinishCase, FinishProblem, FolderRefusal, LinkMissing, LinksMissing, ModulesUndone, NotOpened, ProgressStep, RunFailure,
};

#[test]
fn an_update_stages_while_hexway_runs_pins_after_it_quits_and_writes_the_entry_last() {
    let mut hands = Recorder::default();
    let end = run_install(&mut hands, &update());
    assert_eq!(end, RunEnd::Finished(FinishCase { reopened: true, ..FinishCase::default() }));
    for (first, then) in [
        ("stage", "wait"),
        ("wait", "quit"),
        ("quit", "settle"),
        ("settle", "pin Upgrade"),
        ("pin Upgrade", "mark"),
        ("mark", "swap"),
        ("swap", "shortcut"),
        ("shortcut", "record"),
        ("record", "apps entry"),
        ("apps entry", "settle modules"),
        ("settle modules", "sign in Leave"),
        ("sign in Leave", "start new"),
        ("start new", "keep previous"),
    ] {
        assert!(hands.before(first, then), "{first} before {then}: {:?}", hands.calls);
    }
    let waits: Vec<usize> = hands.calls.iter().enumerate().filter(|(_, call)| *call == "wait").map(|(at, _)| at).collect();
    let pinned = hands.calls.iter().position(|call| call == "pin Upgrade");
    assert!(waits.len() == 3 && pinned < Some(waits[1]), "a stop is answered before the quit, once all quit, and at the commit point");
    assert!(!hands.had("unstage") && !hands.had("reopen old"));
}

#[test]
fn a_fresh_install_quits_nothing_pins_nothing_and_says_the_settings_from_before() {
    let mut hands = Recorder::default();
    let end = run_install(&mut hands, &fresh());
    assert_eq!(end, RunEnd::Finished(FinishCase { settings_found: true, ..FinishCase::default() }));
    assert!(!hands.had("quit") && !hands.had("settle") && !hands.calls.iter().any(|call| call.starts_with("pin")));
    assert!(hands.had("sign in Point") && !hands.had("start new"), "Finish opens it, after the window");
    assert_eq!(hands.calls.iter().filter(|call| call.starts_with("report")).count(), 3);
}

#[test]
fn a_hexway_that_will_not_quit_waits_on_the_person_and_ending_it_settles_the_taskbar() {
    let mut hands = Recorder {
        quits: vec![QuitAnswer::StillRunning, QuitAnswer::StillRunning, QuitAnswer::Ended],
        answers: vec![Answer::TryAgain, Answer::End],
        ..Recorder::default()
    };
    let end = run_install(&mut hands, &update());
    assert_eq!(end, RunEnd::Finished(FinishCase { reopened: true, ended: true, ..FinishCase::default() }));
    assert_eq!(hands.calls.iter().filter(|call| *call == "ask NotQuitting").count(), 2);
    assert!(hands.before("end", "settle") && hands.before("settle", "swap"));
    let mut gave_up =
        Recorder { quits: vec![QuitAnswer::StillRunning], answers: vec![Answer::Stop], late_hexway: true, ..Recorder::default() };
    assert_eq!(run_install(&mut gave_up, &update()), RunEnd::Stopped);
    assert!(gave_up.had("unstage") && !gave_up.had("reopen old"), "it never quit: nothing to reopen");
    assert!(!gave_up.had("swap") && !gave_up.had("settle"), "a stop waits for nothing");
    assert!(gave_up.before("ask NotQuitting", "settle once"), "a Hexway gone since leaves its taskbar to Setup");
}

#[test]
fn a_failed_save_point_puts_everything_back_and_try_again_runs_it_all_again() {
    let mut hands = Recorder { pin_fails: true, answers: vec![Answer::Stop], ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Stopped);
    assert!(hands.had("ask SavePoint"));
    assert!(hands.before("unstage", "ask SavePoint") && hands.before("reopen old", "ask SavePoint"));
    assert!(!hands.had("mark") && !hands.had("swap"), "nothing past the save point");
    let mut again = Recorder { pin_fails: true, answers: vec![Answer::TryAgain, Answer::Stop], ..Recorder::default() };
    run_install(&mut again, &update());
    assert_eq!(again.calls.iter().filter(|call| *call == "stage").count(), 2, "the whole run again");
}

#[test]
fn a_held_file_at_the_swap_puts_the_record_back_and_asks() {
    let mut hands = Recorder { swaps: vec![Err(SwapFailure::InUse), Ok(())], answers: vec![Answer::TryAgain], ..Recorder::default() };
    let end = run_install(&mut hands, &update());
    assert!(matches!(end, RunEnd::Finished(_)), "{end:?}");
    assert!(hands.before("restore record", "ask InUse") && hands.before("reopen old", "ask InUse"));
}

#[test]
fn a_failure_past_the_commit_puts_the_old_program_back() {
    let mut hands = Recorder { record_fails: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Failed(RunFailure::Other));
    for call in ["unshortcut", "unswap", "restore record", "unstage", "reopen old", "unprepare"] {
        assert!(hands.had(call), "{call}: {:?}", hands.calls);
    }
    assert!(hands.before("unswap", "reopen old"));
    assert!(!hands.had("apps entry") && !hands.had("start new"));
}

#[test]
fn only_a_run_that_stands_settles_the_modules_and_it_says_when_hexway_runs_again() {
    let runs = [
        Recorder { record_fails: true, ..Recorder::default() },
        Recorder { pin_fails: true, answers: vec![Answer::Stop], ..Recorder::default() },
        Recorder { swaps: vec![Err(SwapFailure::InUse)], answers: vec![Answer::Stop], ..Recorder::default() },
        Recorder { swaps: vec![Err(SwapFailure::Other)], ..Recorder::default() },
        Recorder { stop_while_quitting: true, ..Recorder::default() },
    ];
    for mut hands in runs {
        let end = run_install(&mut hands, &update());
        assert!(!matches!(end, RunEnd::Finished(_)), "{end:?}");
        assert!(!hands.calls.iter().any(|call| call.starts_with("settle modules")), "{:?}", hands.calls);
    }
    let mut late = Recorder { late_hexway: true, ..Recorder::default() };
    assert!(matches!(run_install(&mut late, &update()), RunEnd::Finished(_)));
    assert!(late.had("settle modules, Hexway runs"), "{:?}", late.calls);
    // What it could not do ends in the finish, the install standing.
    let undone = ModulesUndone { not_added: true, history_left: true, history_linked: true, left_out: true };
    let mut short = Recorder { modules_undone: undone, ..Recorder::default() };
    let RunEnd::Finished(case) = run_install(&mut short, &update()) else { panic!("it stands") };
    assert_eq!((case.modules, case.reopened), (undone, true));
}

#[test]
fn a_shortcut_that_cannot_be_written_undoes_nothing_and_is_said_at_the_end() {
    let mut hands = Recorder { desktop_fails: true, ..Recorder::default() };
    let end = run_install(&mut hands, &fresh());
    let missing = LinksMissing { start_menu: None, desktop: Some(LinkMissing::Blocked) };
    assert_eq!(end, RunEnd::Finished(FinishCase { settings_found: true, missing, ..FinishCase::default() }));
    assert!(hands.before("shortcut", "record") && hands.before("record", "apps entry"));
    assert!(!hands.had("unshortcut") && !hands.had("unswap") && !hands.had("unprepare"));
}

#[test]
fn a_folder_refused_at_the_start_writes_nothing() {
    let mut hands = Recorder { refused: Some(FolderRefusal::HardLinks), ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &fresh()), RunEnd::Refused(FolderRefusal::HardLinks));
    assert_eq!(hands.calls, ["report Check", "prepare", "unprepare"]);
    let mut cancelled = Recorder { stage: vec![Err(StageFailure::Cancelled)], ..Recorder::default() };
    run_install(&mut cancelled, &fresh());
    assert!(cancelled.before("prepare", "stage") && cancelled.before("unstage", "unprepare"), "the made folder goes");
}

#[test]
fn a_stop_or_a_full_disk_while_staging_changes_nothing_and_quits_nothing() {
    let mut stopped = Recorder { stage: vec![Err(StageFailure::Cancelled)], ..Recorder::default() };
    assert_eq!(run_install(&mut stopped, &update()), RunEnd::Cancelled);
    assert!(stopped.had("unstage") && !stopped.had("quit"));
    let mut full = Recorder { stage: vec![Err(StageFailure::DiskFull)], ..Recorder::default() };
    assert_eq!(run_install(&mut full, &update()), RunEnd::Failed(RunFailure::DiskFull));
    assert!(!full.had("quit"));
    let mut no_room = Recorder { no_room: true, ..Recorder::default() };
    assert_eq!(run_install(&mut no_room, &fresh()), RunEnd::Failed(RunFailure::DiskFull));
    assert!(!no_room.had("stage"));
}

#[test]
fn a_stop_confirmed_after_hexway_quit_opens_it_again_and_swaps_nothing() {
    let mut hands = Recorder { stop_while_quitting: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Cancelled);
    assert!(hands.before("quit", "reopen old") && hands.had("unstage"));
    assert!(!hands.had("mark") && !hands.had("swap"));
    let mut early = Recorder { cancelled: true, ..Recorder::default() };
    assert_eq!(run_install(&mut early, &update()), RunEnd::Cancelled);
    assert!(early.had("unstage") && !early.had("quit"), "stopped while staging");
    let mut late = Recorder { quits: vec![QuitAnswer::Cancelled], late_hexway: true, ..Recorder::default() };
    assert_eq!(run_install(&mut late, &update()), RunEnd::Cancelled);
    assert!(late.had("unstage") && !late.had("reopen old"), "it never quit");
}

#[test]
fn a_start_windows_refuses_shows_on_the_finish_page() {
    let mut hands = Recorder { start: Some(FinishProblem::NotOpened(NotOpened::Blocked)), ..Recorder::default() };
    let end = run_install(&mut hands, &update());
    let problem = Some(FinishProblem::NotOpened(NotOpened::Blocked));
    assert_eq!(end, RunEnd::Finished(FinishCase { problem, ..FinishCase::default() }));
    assert!(hands.had("keep previous") && !hands.had("clean up"), "it never ran: the one before stays");
}

#[test]
fn the_progress_line_names_the_steps_the_run_takes() {
    assert_eq!(fresh().steps(), [ProgressStep::Check, ProgressStep::Copy, ProgressStep::Shortcuts]);
    assert_eq!(update().steps().len(), 5);
}

#[test]
fn a_failed_installed_apps_entry_is_put_back_with_the_old_program() {
    let mut hands = Recorder { apps_entry_fails: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Failed(RunFailure::Other));
    for call in ["unapps entry", "unshortcut", "unswap", "restore record", "unstage", "reopen old"] {
        assert!(hands.had(call), "{call}: {:?}", hands.calls);
    }
    assert!(hands.before("apps entry", "unapps entry") && hands.before("unapps entry", "unswap"));
    assert!(!hands.had("sign in Leave") && !hands.had("start new"));
}

#[test]
fn a_hexway_started_after_the_first_page_quits_and_opens_again() {
    let mut hands = Recorder { late_hexway: true, ..Recorder::default() };
    let end = run_install(&mut hands, &fresh());
    assert_eq!(end, RunEnd::Finished(FinishCase { reopened: true, settings_found: true, ..FinishCase::default() }));
    assert!(hands.before("stage", "quit") && hands.before("quit", "swap") && hands.had("start new"));
    assert!(!hands.had("report Close") && !hands.had("report Reopen"), "the progress line names neither");
    let mut stopped = Recorder { late_hexway: true, swaps: vec![Err(SwapFailure::Other)], ..Recorder::default() };
    assert_eq!(run_install(&mut stopped, &fresh()), RunEnd::Failed(RunFailure::Other));
    assert!(stopped.had("reopen old"), "a Hexway that quit opens again");
}

#[test]
fn an_open_module_program_quits_before_the_swap_and_never_opens_hexway_after() {
    let mut hands = Recorder { module_open: true, ..Recorder::default() };
    let end = run_install(&mut hands, &fresh());
    assert_eq!(end, RunEnd::Finished(FinishCase { settings_found: true, ..FinishCase::default() }));
    assert!(hands.before("stage", "quit") && hands.before("quit", "swap"));
    assert!(!hands.had("start new"), "no Hexway ran, so none opens");
    let mut stopped = Recorder { module_open: true, swaps: vec![Err(SwapFailure::Other)], ..Recorder::default() };
    assert_eq!(run_install(&mut stopped, &fresh()), RunEnd::Failed(RunFailure::Other));
    assert!(!stopped.had("reopen old"), "a module's program is not opened again");
}
