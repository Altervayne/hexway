//! The restore record on disk when a give-back is not checked: it keeps how
//! the hold ended for whoever settles it, a take while another thread still
//! gives the hold back leaves the record alone, and a hold everyone who
//! could settle it left is the next start's.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::recorder_harness::{HERE, Recorder, steps};
use super::recovery::{SETTLE_BOUND, Settled, may_take, may_take_by_itself, settle};
use super::restore_guard::{Held, HeldSlot};
use super::settle_again::{hold_stands, settle_again};
use super::way_back::{RETRY_AFTER, WayBack, give_back};
use crate::config::scratch::ScratchDirectory;
use crate::config::{Hold, LastEnd, RecordRead, RestoreFile};
use crate::platform::TASKBAR_CALL_BOUND;

const OWN: (u32, u64) = (7, 70);
const HOLD: Hold = Hold { owner_id: OWN.0, owner_started: OWN.1, before: 2, applied: 3, taken_at: 1_791_801_667 };

/// Hands over the record at `path` while auto-hide reads as Hexway set it,
/// the first `sets_ignored` sets not landing.
fn hands_on(path: &Path, sets_ignored: usize) -> Recorder {
    Recorder { state: Some(3), sets_ignored, file: Some(RestoreFile::new(path.to_path_buf())), ..Recorder::default() }
}

fn last_end(path: &Path) -> Option<LastEnd> {
    match RestoreFile::new(path.to_path_buf()).read(HERE) {
        RecordRead::Here(record) if record.hold.is_none() => record.last_end,
        other => panic!("not released: {other:?}"),
    }
}

#[test]
fn a_clean_quit_explorer_did_not_confirm_is_recorded_clean_by_whoever_settles_it() {
    let folder = ScratchDirectory::new("record_end_quit");
    for (way, settler, end) in [
        (WayBack::Quit, WayBack::Guardian, LastEnd::Clean),
        (WayBack::Quit, WayBack::NextLaunch, LastEnd::Clean),
        (WayBack::Panic, WayBack::NextLaunch, LastEnd::Crash),
    ] {
        let path = folder.path.join(format!("{way:?}-{settler:?}.ini"));
        RestoreFile::new(path.clone()).write_hold(HERE, &HOLD).expect("held");
        let mut quitting = hands_on(&path, 2);
        assert!(!give_back(&mut quitting, Some(2), way.last_end()).put_back);
        let mut settling = hands_on(&path, 0);
        let read = settling.read_record();
        assert_eq!(settle(&mut settling, &read, settler.last_end(), |_, _| false), Settled::Restored { checked: true });
        assert_eq!(last_end(&path), Some(end), "{way:?} then {settler:?}");
    }
}

#[test]
fn a_hexway_ended_with_no_give_back_is_recorded_as_its_settler_takes_it() {
    let folder = ScratchDirectory::new("record_end_crash");
    let path = folder.path.join("shell-restore.ini");
    RestoreFile::new(path.clone()).write_hold(HERE, &HOLD).expect("held");
    let mut settling = hands_on(&path, 0);
    let read = settling.read_record();
    settle(&mut settling, &read, WayBack::Guardian.last_end(), |_, _| false);
    assert_eq!(last_end(&path), Some(LastEnd::Crash));
    assert!(!may_take_by_itself(last_end(&path)));
}

#[test]
fn a_take_while_a_worker_gives_the_hold_back_leaves_the_record_to_it() {
    let folder = ScratchDirectory::new("record_end_worker");
    let path = folder.path.join("shell-restore.ini");
    RestoreFile::new(path.clone()).write_hold(HERE, &HOLD).expect("held");
    let slot = HeldSlot::new();
    slot.note(Held { hold: HOLD, record: path.clone(), installation: HERE.to_owned() });
    let settle_own = |slot: &HeldSlot| {
        let mut taking = hands_on(&path, 0);
        let read = taking.read_record();
        let settled = settle(&mut taking, &read, LastEnd::Unknown, |id, started| hold_stands((id, started), OWN, slot.stands(), |_, _| false));
        (settled, steps(&taking).len())
    };
    let back = slot.give_back_with(WayBack::Panic, |_| {
        let (settled, asked) = settle_own(&slot);
        assert_eq!((settled, asked), (Settled::HolderRuns, 1), "read once, nothing changed");
        assert!(!may_take(settled));
        hands_on(&path, 0)
    });
    assert!(back.is_some_and(|back| back.recorded));
    assert_eq!(last_end(&path), Some(LastEnd::Crash), "the worker's own release");
    assert_eq!(settle_own(&slot).0, Settled::Nothing, "a take may follow now");
}

#[test]
fn one_settle_waits_on_explorer_no_longer_than_its_bound() {
    // The slowest settle: every read goes unanswered.
    let folder = ScratchDirectory::new("record_end_bound");
    let path = folder.path.join("shell-restore.ini");
    RestoreFile::new(path.clone()).write_hold(HERE, &HOLD).expect("held");
    let mut hands = Recorder { state: None, sets_ignored: usize::MAX, ..hands_on(&path, 0) };
    let read = hands.read_record();
    settle(&mut hands, &read, WayBack::Guardian.last_end(), |_, _| false);
    let calls = steps(&hands).iter().filter(|step| **step == "read" || step.starts_with("set")).count() as u32;
    assert_eq!(TASKBAR_CALL_BOUND * calls + RETRY_AFTER, SETTLE_BOUND);
}

#[test]
fn a_record_its_settler_left_to_an_asker_that_never_settled_is_put_back_by_the_next_start() {
    let folder = ScratchDirectory::new("record_end_left");
    let path = folder.path.join("shell-restore.ini");
    RestoreFile::new(path.clone()).write_hold(HERE, &HOLD).expect("held");
    let mut guardian = hands_on(&path, 2);
    let read = guardian.read_record();
    let settled = settle(&mut guardian, &read, WayBack::Guardian.last_end(), |_, _| false);
    let settled = settle_again(&mut guardian, settled, || true, |_| panic!("left to the asker"));
    assert_eq!(settled, Settled::Restored { checked: false });
    let mut start = hands_on(&path, 0);
    let read = start.read_record();
    assert!(matches!(read, RecordRead::Here(record) if record.hold == Some(HOLD)), "nothing is lost: {read:?}");
    let settled = settle(&mut start, &read, WayBack::NextLaunch.last_end(), |_, _| false);
    assert_eq!((settled, start.state), (Settled::Restored { checked: true }, Some(2)), "the person's own setting");
    assert_eq!(last_end(&path), Some(LastEnd::Crash), "as the guardian found it");
}

#[test]
fn hexway_and_its_guardian_go_through_the_pure_steps() {
    let start = include_str!("../state/takeover/takeover_start.rs");
    assert!(start.contains("hold_stands((id, started), own_process(), HELD.stands(), process_runs)"));
    assert!(start.contains("self.takeover.start_retry.begin_settle(again);"));
    assert!(start.contains("self.wait_to_settle();"), "a held lock is waited for");
    let retry = include_str!("../state/takeover/takeover_retry.rs");
    assert!(retry.contains("self.settle_at_start(true);"));
    assert!(retry.contains("TakeRefused::Busy => retry.lock_held(),"));
    let due = include_str!("../state/takeover/takeover_due.rs");
    assert!(due.contains("if HELD.stands() {"), "a worker's give-back is left to it");
    assert!(due.contains("due.settle_missed(now);"));
    assert!(due.contains("self.takeover.give_back_due = None;\n        self.release_guardian();"), "told once the record is released");
    let chip = include_str!("../state/takeover/takeover_chip.rs");
    assert!(chip.contains("self.finish_give_back();"));
    let flow = include_str!("../state/takeover/takeover_flow.rs");
    let guard = include_str!("restore_guard.rs");
    // Each mark is kept by name for the whole of its function: `let _ =`
    // would take it off at once.
    let kept_in = |source: &str, function: &str, mark: &str| {
        let body = source.split_once(function).unwrap_or_else(|| panic!("{function} is gone")).1;
        let body = body.split_once("\n    }\n").map_or(body, |(body, _)| body);
        assert!(body.contains(&format!("let {mark};\n")), "{function} is not marked");
    };
    kept_in(start, "fn settle_taskbar_record(", "_giving_back = ShellWorkMark::begin()");
    kept_in(flow, "fn take_taskbar(", "_taking = ShellWorkMark::begin()");
    kept_in(flow, "fn bring_taskbar_back(", "_giving_back = ShellWorkMark::begin()");
    kept_in(guard, "fn restore_held(", "_giving_back = HELD.holds().then(ShellWorkMark::begin)");
    let run = include_str!("../../lib.rs");
    let at = |text: &str| run.find(text).unwrap_or_else(|| panic!("{text} is gone from lib.rs"));
    assert!(at("let starting = ShellWorkMark::starting(") < at("app_state.after_started()") && at("drop(starting)") < at("run_message_loop(&mut"));
    let guardian = include_str!("../guardian/mod.rs");
    assert!(guardian.contains("act(event, owner, hang.way_back(), || host.quit_asked_ago())"));
    assert!(guardian.contains("end_hold(&mut hands, hold, |hands| hands.read_record(), asked, SettleLock::take_within, process_runs)"));
}
