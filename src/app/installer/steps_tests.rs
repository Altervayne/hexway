//! The install's order against hands that only record: staging before any
//! quit, the save point after it, the swap as the commit point, every
//! failure before it putting everything back and opening the old Hexway
//! again, every failure after it putting the old program back, and the
//! person's answers to a failure.

// -- Crate Imports --
use super::sign_in::SignIn;
use super::steps::{
    Answer, InstallJob, QuitAnswer, RunEnd, SetupHands, StageFailure, SwapFailure, run_install,
};
use crate::config::VersionChange;
use crate::ui::{FinishCase, FinishProblem, InstallerFlow, NotOpened, ProgressStep, RunFailure};

/// Hands that record each call and answer as told.
#[derive(Default)]
struct Recorder {
    calls: Vec<String>,
    stage: Vec<Result<(), StageFailure>>,
    quits: Vec<QuitAnswer>,
    answers: Vec<Answer>,
    pin_fails: bool,
    swaps: Vec<Result<(), SwapFailure>>,
    shortcut_fails: bool,
    start: Option<FinishProblem>,
    cancelled: bool,
    /// The person's stop lands while the running Hexway quits.
    stop_while_quitting: bool,
    no_room: bool,
    apps_entry_fails: bool,
    /// A Hexway started after the first page.
    late_hexway: bool,
}

impl Recorder {
    fn note(&mut self, call: impl Into<String>) {
        self.calls.push(call.into());
    }

    fn had(&self, call: &str) -> bool {
        self.calls.iter().any(|made| made == call)
    }

    fn before(&self, first: &str, then: &str) -> bool {
        let at = |call: &str| self.calls.iter().position(|made| made == call);
        at(first).zip(at(then)).is_some_and(|(first, then)| first < then)
    }
}

impl SetupHands for Recorder {
    fn report(&mut self, step: ProgressStep) {
        self.note(format!("report {step:?}"));
    }
    fn cancelled(&self) -> bool {
        self.cancelled
    }
    fn wait_while_asked(&mut self) {
        self.note("wait");
    }
    fn ask(&mut self, failure: RunFailure) -> Answer {
        self.note(format!("ask {failure:?}"));
        if self.answers.is_empty() { Answer::Stop } else { self.answers.remove(0) }
    }
    fn repair_leftovers(&mut self) {
        self.note("repair");
    }
    fn has_room(&self) -> bool {
        !self.no_room
    }
    fn stage(&mut self) -> Result<(), StageFailure> {
        self.note("stage");
        if self.stage.is_empty() { Ok(()) } else { self.stage.remove(0) }
    }
    fn unstage(&mut self) {
        self.note("unstage");
    }
    fn finds_running(&mut self) -> bool {
        self.late_hexway
    }
    fn quit_hexways(&mut self, end: bool) -> QuitAnswer {
        self.note(if end { "end" } else { "quit" });
        self.cancelled |= self.stop_while_quitting;
        if self.quits.is_empty() { QuitAnswer::Ended } else { self.quits.remove(0) }
    }
    fn settle_taskbar(&mut self) {
        self.note("settle");
    }
    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        self.note(format!("pin {change:?}"));
        if self.pin_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn reopen_old(&mut self) {
        self.note("reopen old");
    }
    fn mark_installing(&mut self) -> Result<(), String> {
        self.note("mark");
        Ok(())
    }
    fn restore_record(&mut self) {
        self.note("restore record");
    }
    fn swap(&mut self) -> Result<(), SwapFailure> {
        self.note("swap");
        if self.swaps.is_empty() { Ok(()) } else { self.swaps.remove(0) }
    }
    fn unswap(&mut self) {
        self.note("unswap");
    }
    fn write_shortcut(&mut self) -> Result<(), String> {
        self.note("shortcut");
        if self.shortcut_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn unwrite_shortcut(&mut self) {
        self.note("unshortcut");
    }
    fn finish_record(&mut self) -> Result<(), String> {
        self.note("record");
        Ok(())
    }
    fn write_apps_entry(&mut self) -> Result<(), String> {
        self.note("apps entry");
        if self.apps_entry_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn unwrite_apps_entry(&mut self) {
        self.note("unapps entry");
    }
    fn set_sign_in(&mut self, sign_in: SignIn) {
        self.note(format!("sign in {sign_in:?}"));
    }
    fn start_new(&mut self) -> Result<(), FinishProblem> {
        self.note("start new");
        self.start.map_or(Ok(()), Err)
    }
    fn clean_up(&mut self) {
        self.note("clean up");
    }
}

fn update() -> InstallJob {
    InstallJob {
        flow: InstallerFlow::Update,
        running: true,
        version_change: Some(VersionChange::Upgrade),
        sign_in: SignIn::Leave,
        settings_found: false,
    }
}

fn fresh() -> InstallJob {
    InstallJob { flow: InstallerFlow::Install, running: false, version_change: None, sign_in: SignIn::Point, settings_found: true }
}

#[test]
fn an_update_stages_while_hexway_runs_pins_after_it_quits_and_writes_the_entry_last() {
    let mut hands = Recorder::default();
    let end = run_install(&mut hands, &update());
    assert_eq!(end, RunEnd::Finished(FinishCase { reopened: true, ..FinishCase::default() }));
    for (first, then) in [
        ("stage", "wait"),
        ("wait", "quit"),
        ("quit", "pin Upgrade"),
        ("pin Upgrade", "mark"),
        ("mark", "swap"),
        ("swap", "shortcut"),
        ("shortcut", "record"),
        ("record", "apps entry"),
        ("apps entry", "sign in Leave"),
        ("sign in Leave", "start new"),
        ("start new", "clean up"),
    ] {
        assert!(hands.before(first, then), "{first} before {then}: {:?}", hands.calls);
    }
    let waits: Vec<usize> = hands.calls.iter().enumerate().filter(|(_, call)| *call == "wait").map(|(at, _)| at).collect();
    let pinned = hands.calls.iter().position(|call| call == "pin Upgrade");
    assert!(waits.len() == 2 && pinned < Some(waits[1]), "a stop is answered before the quit and at the commit point");
    assert!(!hands.had("unstage") && !hands.had("reopen old"));
}

#[test]
fn a_fresh_install_quits_nothing_pins_nothing_and_says_the_settings_from_before() {
    let mut hands = Recorder::default();
    let end = run_install(&mut hands, &fresh());
    assert_eq!(end, RunEnd::Finished(FinishCase { settings_found: true, ..FinishCase::default() }));
    assert!(!hands.had("quit") && !hands.calls.iter().any(|call| call.starts_with("pin")));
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
    let mut gave_up = Recorder { quits: vec![QuitAnswer::StillRunning], answers: vec![Answer::Stop], ..Recorder::default() };
    assert_eq!(run_install(&mut gave_up, &update()), RunEnd::Stopped);
    assert!(gave_up.had("unstage") && !gave_up.had("reopen old"), "it never quit: nothing to reopen");
    assert!(!gave_up.had("swap"));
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
    let mut hands = Recorder { shortcut_fails: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Failed(RunFailure::Other));
    for call in ["unshortcut", "unswap", "restore record", "unstage", "reopen old"] {
        assert!(hands.had(call), "{call}: {:?}", hands.calls);
    }
    assert!(hands.before("unswap", "reopen old"));
    assert!(!hands.had("apps entry") && !hands.had("start new"));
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
    let mut late = Recorder { quits: vec![QuitAnswer::Cancelled], ..Recorder::default() };
    assert_eq!(run_install(&mut late, &update()), RunEnd::Cancelled);
    assert!(late.had("unstage") && !late.had("reopen old"), "it never quit");
}

#[test]
fn a_start_windows_refuses_shows_on_the_finish_page() {
    let mut hands = Recorder { start: Some(FinishProblem::NotOpened(NotOpened::Blocked)), ..Recorder::default() };
    let end = run_install(&mut hands, &update());
    let problem = Some(FinishProblem::NotOpened(NotOpened::Blocked));
    assert_eq!(end, RunEnd::Finished(FinishCase { problem, ..FinishCase::default() }));
    assert!(hands.had("clean up"));
}

#[test]
fn the_progress_line_names_the_steps_the_run_takes() {
    assert_eq!(fresh().steps(), [ProgressStep::Check, ProgressStep::Copy, ProgressStep::StartMenu]);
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
