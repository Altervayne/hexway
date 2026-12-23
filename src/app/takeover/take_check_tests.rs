//! A take stands only on what reads back, on the hands that only record:
//! auto-hide must read as set before anything hides, and the main taskbar
//! window must read hidden after the hide; a take that finds either not so,
//! that has no taskbar to hide, or whose tray is not taken stops listening
//! and gives back what it set, the state found before put back and the
//! release recorded clean. A take no guardian watches changes nothing. A
//! self-check that fails before the tray is first never takes it; one that
//! fails once it is gives the tray back with the rest. A give-back nobody
//! could read back is never recorded as done.

// -- Crate Imports --
use super::touch_check::{ShellTouch, TakeStage};
use super::way_back::{TakeRefusal, give_back, take_over};
use super::recorder_harness::{Recorder, steps};
use crate::config::LastEnd;

#[test]
fn a_take_whose_auto_hide_does_not_read_back_hides_nothing_and_puts_back_what_it_set() {
    let mut hands = Recorder { sets_ignored: 1, ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::StateNotApplied));
    assert_eq!(
        steps(&hands),
        ["read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "unwatch", "show", "tray", "set 2", "read", "release Clean"]
    );
    assert!(!hands.watching && hands.state == Some(2), "nothing left set");
}

#[test]
fn a_take_whose_main_window_does_not_read_hidden_settles_no_band_and_gives_back() {
    let mut hands = Recorder { shows_again: true, ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::NotHidden));
    assert_eq!(
        steps(&hands),
        [
            "read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "await hidden", "unwatch", "show", "tray", "set 2",
            "read", "release Clean"
        ]
    );
    assert!(!hands.hidden && hands.state == Some(2), "no taskbar is left hidden");
}

#[test]
fn a_take_with_no_taskbar_to_hide_puts_back_what_it_set() {
    let mut hands = Recorder { taskbars: false, ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::NotHidden));
    assert_eq!(
        steps(&hands),
        ["read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "unwatch", "show", "tray", "set 2", "read", "release Clean"],
        "nothing hid, so nothing is waited for"
    );
    assert_eq!(hands.state, Some(2));
}

#[test]
fn a_take_whose_tray_is_not_taken_gives_everything_back() {
    let mut hands = Recorder { tray_takes: false, ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::NoTray));
    assert_eq!(
        steps(&hands),
        [
            "read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "await hidden", "bands", "take tray", "unwatch",
            "show", "tray", "set 2", "read", "release Clean"
        ]
    );
    assert!(!hands.hidden && hands.state == Some(2), "no taskbar is left hidden with no tray");
}

#[test]
fn a_take_with_auto_hide_already_on_still_reads_it_back_and_waits_for_the_hide() {
    let mut hands = Recorder { state: Some(3), ..Recorder::default() };
    take_over(&mut hands, (1, 1), 0).expect("taken");
    assert_eq!(steps(&hands), ["read", "guardian", "hold 3 3", "watch", "set 3", "read", "hide", "await hidden", "bands", "take tray"]);
    assert!(hands.hidden && hands.watching);
}

#[test]
fn a_take_with_no_guardian_records_nothing_and_changes_nothing() {
    let mut hands = Recorder { guardian: false, ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::NoGuardian));
    assert_eq!(steps(&hands), ["read", "guardian"], "no guardian, no take");
    assert!(!hands.watching && hands.state == Some(2));
}

#[test]
fn a_check_before_the_tray_refuses_the_take_without_taking_the_tray_and_gives_back() {
    let touch = ShellTouch::AppbarCopy;
    let mut hands = Recorder { touch_fails: Some((TakeStage::BeforeTray, touch)), ..Recorder::default() };
    assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::WindowsChanged(touch)));
    let given_back = ["unwatch", "show", "tray", "set 2", "read", "release Clean"];
    assert_eq!(steps(&hands)[..10], ["read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "await hidden", "bands"]);
    assert_eq!(steps(&hands)[10..], given_back, "the tray is never taken");
    assert!(!hands.hidden && hands.state == Some(2));
}

#[test]
fn a_check_once_the_tray_is_first_gives_the_tray_and_the_taskbar_back() {
    for touch in [ShellTouch::FirstTray, ShellTouch::IconLayouts, ShellTouch::Forwarding] {
        let mut hands = Recorder { touch_fails: Some((TakeStage::AfterTray, touch)), ..Recorder::default() };
        assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::WindowsChanged(touch)));
        assert_eq!(steps(&hands)[9..], ["bands", "take tray", "unwatch", "show", "tray", "set 2", "read", "release Clean"], "{touch:?}");
        assert_eq!(TakeRefusal::WindowsChanged(touch).touch(), Some(touch));
    }
}

#[test]
fn a_forced_auto_hide_or_hide_failure_refuses_as_its_read_back_would() {
    let mut auto_hide = Recorder { forced: Some(ShellTouch::AutoHide), ..Recorder::default() };
    assert_eq!(take_over(&mut auto_hide, (1, 1), 0), Err(TakeRefusal::StateNotApplied));
    assert!(!steps(&auto_hide).contains(&"hide"), "nothing hid");
    let mut hide = Recorder { forced: Some(ShellTouch::HideWindows), ..Recorder::default() };
    assert_eq!(take_over(&mut hide, (1, 1), 0), Err(TakeRefusal::NotHidden));
    assert!(steps(&hide).contains(&"hide") && !hide.hidden, "hidden, then shown again");
    assert_eq!(TakeRefusal::StateNotApplied.touch(), Some(ShellTouch::AutoHide));
    assert_eq!(TakeRefusal::NotHidden.touch(), Some(ShellTouch::HideWindows));
    assert_eq!(TakeRefusal::NoTray.touch(), None);
    let mut other = Recorder { forced: Some(ShellTouch::TrayCommands), ..Recorder::default() };
    assert!(take_over(&mut other, (1, 1), 0).is_ok(), "a touch the take does not check");
}

#[test]
fn a_take_an_explorer_stops_answering_is_refused_and_its_record_keeps_the_person_s_state() {
    // Whether its sets land or not: with no read back the take never stands,
    // and a give-back nobody could check does not release the record.
    for sets_ignored in [0, usize::MAX] {
        let mut hands = Recorder { answered_reads: 1, sets_ignored, ..Recorder::default() };
        assert_eq!(take_over(&mut hands, (1, 1), 0), Err(TakeRefusal::StateNotApplied));
        let done = steps(&hands);
        assert!(done.contains(&"hold 2 3") && !done.contains(&"hide"), "{done:?}");
        assert_eq!(done.iter().filter(|step| **step == "set 2").count(), 2, "put back, and once more");
        assert!(!done.iter().any(|step| step.starts_with("release")), "the record stands");
    }
}

#[test]
fn an_answer_that_cannot_be_trusted_is_never_taken_for_a_put_back() {
    // Hexway's own tray window would answer for Explorer's: the state reads
    // as unknown, so the give-back is unchecked and the record stays held.
    let mut hands = Recorder { state: None, sets_ignored: 2, ..Recorder::default() };
    let back = give_back(&mut hands, Some(0), LastEnd::Crash);
    assert!(!back.put_back && !back.recorded);
    assert!(!steps(&hands).contains(&"release Crash"), "the next start tries again");
}
