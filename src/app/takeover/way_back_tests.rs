//! The take and every way back, on hands that only record: the record is
//! written before any Windows setting changes, a take that cannot record
//! changes nothing, the bands settle once the taskbar is hidden and before
//! Hexway's tray is first, a give-back shows the taskbar first, lets the tray
//! go, and puts auto-hide back last, checked and tried once more, and only a
//! checked one records the release, with the end each way back names. A
//! record nobody gave back is settled the same way.

// -- Crate Imports --
use super::recorder_harness::{Recorder, steps};
use super::recovery::{Settled, settle};
use super::touch_check::ShellTouch;
use super::way_back::{AUTO_HIDE, TakeRefusal, WayBack, give_back, original_of, take_over};
use crate::config::{Hold, LastEnd, RecordRead, RestoreRecord};

#[test]
fn a_take_records_before_it_changes_anything() {
    let mut hands = Recorder::default();
    let hold = take_over(&mut hands, (14212, 99), 1_000).expect("taken");
    let take = ["read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "await hidden", "bands", "take tray"];
    assert_eq!(steps(&hands), take);
    assert_eq!(hold, Hold { owner_id: 14212, owner_started: 99, before: 2, applied: 2 | AUTO_HIDE, taken_at: 1_000 });
    let mut already = Recorder { state: Some(3), ..Recorder::default() };
    take_over(&mut already, (1, 1), 0).expect("taken");
    assert_eq!(already.steps[2], "hold 3 3", "auto-hide already on is put back on");
}

#[test]
fn a_take_settles_the_bands_once_the_taskbar_is_hidden_and_before_the_tray_is_first() {
    let mut hands = Recorder::default();
    take_over(&mut hands, (1, 1), 0).expect("taken");
    let at = |step: &str| hands.steps.iter().position(|taken| taken == step).expect(step);
    assert!(at("set 3") < at("bands") && at("hide") < at("bands"), "after auto-hide and the hide");
    assert!(at("bands") < at("take tray"), "while the shell's appbar calls still reach Explorer");
    let mut not_hidden = Recorder { taskbars: false, ..Recorder::default() };
    assert_eq!(take_over(&mut not_hidden, (1, 1), 0), Err(TakeRefusal::NotHidden));
    assert!(!steps(&not_hidden).contains(&"bands"), "a take that hides nothing settles no band");
}

#[test]
fn a_take_that_cannot_record_changes_nothing() {
    let mut unread = Recorder { state: None, ..Recorder::default() };
    assert_eq!(take_over(&mut unread, (1, 1), 0), Err(TakeRefusal::StateUnread));
    assert_eq!(steps(&unread), ["read"]);
    let mut no_record = Recorder { record_writes: false, ..Recorder::default() };
    assert_eq!(take_over(&mut no_record, (1, 1), 0), Err(TakeRefusal::NoRecord));
    assert_eq!(steps(&no_record), ["read", "guardian", "hold 2 3"], "no record, no takeover");
}

#[test]
fn every_way_back_shows_the_taskbar_first_and_records_its_own_end_last() {
    let ends = [
        (WayBack::TurnedOff, "release Clean"),
        (WayBack::TrialRanOut, "release Clean"),
        (WayBack::Quit, "release Clean"),
        (WayBack::ClosedFromOutside, "release Clean"),
        (WayBack::SessionEnd, "release Clean"),
        (WayBack::ResetAll, "release Clean"),
        (WayBack::ShownAgain, "release Clean"),
        (WayBack::TrayLost, "release Clean"),
        (WayBack::RestoreCommand, "release Unknown"),
        (WayBack::Panic, "release Crash"),
        (WayBack::NextLaunch, "release Unknown"),
        (WayBack::Guardian, "release Crash"),
        (WayBack::Hang, "release Hang"),
        (WayBack::WindowsChanged(ShellTouch::ShowEvents), "release Clean"),
    ];
    for (way, release) in ends {
        let mut hands = Recorder { state: Some(3), ..Recorder::default() };
        let back = give_back(&mut hands, Some(2), way.last_end());
        assert_eq!(steps(&hands), ["show", "tray", "set 2", "read", release], "{way:?}");
        assert!(back.put_back && back.recorded, "{way:?}");
        assert_eq!(hands.state, Some(2), "{way:?}");
    }
}

#[test]
fn a_give_back_that_does_not_land_is_tried_once_more_and_never_recorded_clean_unchecked() {
    let mut once = Recorder { state: Some(3), sets_ignored: 1, ..Recorder::default() };
    let back = give_back(&mut once, Some(2), LastEnd::Clean);
    assert_eq!(steps(&once), ["show", "tray", "set 2", "read", "ended Clean", "pause 2", "set 2", "read", "release Clean"]);
    assert!(back.put_back && back.recorded);
    let mut never = Recorder { state: Some(3), sets_ignored: 2, ..Recorder::default() };
    let back = give_back(&mut never, Some(2), LastEnd::Clean);
    assert_eq!(steps(&never), ["show", "tray", "set 2", "read", "ended Clean", "pause 2", "set 2", "read"], "the record stays held");
    assert!(!back.put_back && !back.recorded);
}

#[test]
fn a_give_back_with_no_known_original_changes_no_setting() {
    let mut hands = Recorder { state: Some(3), ..Recorder::default() };
    let back = give_back(&mut hands, None, LastEnd::Unknown);
    assert_eq!(steps(&hands), ["show", "tray", "release Unknown"]);
    assert!(back.put_back && back.recorded);
    assert_eq!(hands.state, Some(3), "auto-hide left as it is");
}

#[test]
fn what_is_put_back_is_the_state_before_unless_someone_changed_it_since() {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
    assert_eq!(original_of(&hold, Some(3)), 2);
    assert_eq!(original_of(&hold, Some(0)), 0, "turned off by hand while held");
    assert_eq!(original_of(&hold, None), 2);
}

#[test]
fn a_start_after_hexway_was_ended_puts_the_taskbar_back_and_records_an_unknown_end() {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 0, applied: 1, taken_at: 0 };
    let read = RecordRead::Here(RestoreRecord { hold: Some(hold), ..RestoreRecord::default() });
    let mut hands = Recorder { state: Some(1), hidden: true, ..Recorder::default() };
    let settled = settle(&mut hands, &read, WayBack::NextLaunch.last_end(), |_, _| false);
    assert_eq!(settled, Settled::Restored { checked: true });
    assert_eq!(steps(&hands), ["read", "show", "tray", "set 0", "read", "release Unknown"]);
    let mut running = Recorder::default();
    assert_eq!(settle(&mut running, &read, LastEnd::Unknown, |_, _| true), Settled::HolderRuns);
    assert_eq!(steps(&running), ["read"], "a live holder's hold is its own");
}

#[test]
fn a_damaged_or_lost_record_only_shows_the_taskbar_and_a_foreign_one_is_set_aside() {
    let mut damaged = Recorder { state: Some(3), hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut damaged, &RecordRead::Damaged, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&damaged), ["read", "aside Damaged", "show", "tray", "release Unknown"]);
    assert_eq!(damaged.state, Some(3));
    let mut lost = Recorder { hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut lost, &RecordRead::Absent, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&lost), ["read", "show", "tray", "release Unknown"]);
    let mut foreign = Recorder::default();
    assert_eq!(settle(&mut foreign, &RecordRead::Foreign, LastEnd::Unknown, |_, _| false), Settled::Foreign);
    assert_eq!(steps(&foreign), ["read", "aside Foreign"], "nothing of this PC changes");
    let mut foreign_hidden = Recorder { state: Some(3), hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut foreign_hidden, &RecordRead::Foreign, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&foreign_hidden), ["read", "aside Foreign", "show", "tray", "release Unknown"], "shown at the first start");
    assert_eq!(foreign_hidden.state, Some(3), "no setting changed");
    let mut nothing = Recorder::default();
    assert_eq!(settle(&mut nothing, &RecordRead::Absent, LastEnd::Unknown, |_, _| false), Settled::Nothing);
    assert_eq!(steps(&nothing), ["read"]);
}
