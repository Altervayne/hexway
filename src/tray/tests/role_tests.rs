//! Holding the role: raise again when Explorer's tray comes first, look
//! again 100 ms and 600 ms after the take, the retake and each change, stand
//! aside the moment Explorer's tray window goes or is replaced, take the role
//! again 4 s after Explorer's own `TaskbarCreated`, and 15 s after standing
//! aside when that broadcast never comes but Explorer's tray is there.

use crate::tray::{
    FIRST_RECHECK, REBROADCAST_SPACING, REORDER_SPACING, RETAKE_DELAY, RoleAction, RoleHold, SECOND_RECHECK, STAND_ASIDE_LIMIT,
    TrayLook,
};

const TAKEN: [RoleAction; 3] = [RoleAction::Raise, RoleAction::Broadcast, RoleAction::ArmRechecks];

const EXPLORER: Option<isize> = Some(0x4_0010);
const NEW_EXPLORER: Option<isize> = Some(0x9_0020);

fn look(ours_first: bool, explorer: Option<isize>) -> TrayLook {
    TrayLook { ours_first, explorer }
}

fn held() -> RoleHold {
    let mut hold = RoleHold::default();
    assert_eq!(hold.take(look(false, EXPLORER)), TAKEN, "the raise is looked at again after Explorer settles");
    hold
}

#[test]
fn taking_the_role_raises_and_broadcasts_once() {
    let mut hold = held();
    assert!(hold.take(look(true, EXPLORER)).is_empty(), "already held");
    assert_eq!((FIRST_RECHECK, SECOND_RECHECK, RETAKE_DELAY), (100, 600, 4000));
}

#[test]
fn a_foreground_change_raises_when_explorer_came_first_and_always_arms_the_rechecks() {
    let mut hold = held();
    assert_eq!(hold.foreground_changed(look(true, EXPLORER), 0), [RoleAction::ArmRechecks]);
    assert_eq!(hold.foreground_changed(look(false, EXPLORER), 0), [RoleAction::Raise, RoleAction::ArmRechecks]);
    assert!(hold.recheck(look(true, EXPLORER), 0).is_empty());
    assert_eq!(hold.recheck(look(false, EXPLORER), 0), [RoleAction::Raise], "a recheck arms nothing more");
}

#[test]
fn explorer_s_tray_window_going_or_changing_stands_aside_and_raises_nothing() {
    for gone in [None, NEW_EXPLORER] {
        let mut hold = held();
        let stood = hold.foreground_changed(look(false, gone), 0);
        assert_eq!(stood, [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)], "{gone:?}: never raised while Explorer starts");
        assert!(hold.foreground_changed(look(false, gone), 0).is_empty());
        assert!(hold.recheck(look(false, gone), 0).is_empty());
        assert_eq!(hold.retake_due(look(false, gone), 0), [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)], "no retake before Explorer's broadcast");
        assert_eq!(hold.taskbar_created(1000), [RoleAction::ArmRetake(RETAKE_DELAY)]);
        assert!(hold.foreground_changed(look(false, gone), 0).is_empty(), "still nothing in the 4 s");
        assert_eq!(hold.retake_due(look(false, gone), 4999), [RoleAction::ArmRetake(1)], "a timer that came early");
        let explorer = gone.or(NEW_EXPLORER);
        assert_eq!(hold.retake_due(look(false, explorer), 5000), TAKEN, "the retake is looked at again too");
        assert_eq!(hold.foreground_changed(look(false, explorer), 0), [RoleAction::Raise, RoleAction::ArmRechecks]);
    }
}

#[test]
fn a_recheck_also_notices_explorer_restarting() {
    let mut hold = held();
    hold.foreground_changed(look(true, EXPLORER), 0);
    assert_eq!(hold.recheck(look(false, NEW_EXPLORER), 0), [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)]);
    assert!(hold.recheck(look(false, NEW_EXPLORER), 0).is_empty());
}

#[test]
fn a_second_broadcast_from_explorer_waits_the_full_delay_again() {
    let mut hold = held();
    assert_eq!(hold.taskbar_created(0), [RoleAction::ArmRetake(RETAKE_DELAY)], "a broadcast while held is a restart");
    assert_eq!(hold.taskbar_created(3000), [RoleAction::ArmRetake(RETAKE_DELAY)]);
    assert!(hold.foreground_changed(look(false, EXPLORER), 0).is_empty());
    assert_eq!(hold.retake_due(look(false, EXPLORER), 4000), [RoleAction::ArmRetake(3000)], "counted from the last");
    assert_eq!(hold.retake_due(look(false, EXPLORER), 7000), TAKEN);
}

#[test]
fn explorer_absent_at_the_take_then_arriving_is_a_restart_too() {
    let mut hold = RoleHold::default();
    hold.take(look(true, None));
    assert_eq!(hold.foreground_changed(look(true, None), 0), [RoleAction::ArmRechecks]);
    assert_eq!(hold.foreground_changed(look(false, EXPLORER), 0), [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)]);
}

#[test]
fn given_back_the_hold_does_nothing_at_all() {
    let mut hold = held();
    assert!(hold.holds());
    hold.taskbar_created(0);
    assert!(hold.holds(), "standing aside or retaking is still holding");
    hold.give_back();
    assert!(!hold.holds());
    assert!(hold.foreground_changed(look(false, EXPLORER), 0).is_empty());
    assert!(hold.recheck(look(false, EXPLORER), 0).is_empty());
    assert!(hold.taskbar_created(0).is_empty());
    assert!(hold.retake_due(look(false, EXPLORER), 9000).is_empty());
    assert_eq!(hold.take(look(false, EXPLORER)), TAKEN, "and may be taken again");
}

#[test]
fn a_broadcast_that_never_comes_ends_the_stand_aside_once_explorer_s_tray_is_there() {
    let mut hold = held();
    assert_eq!(hold.foreground_changed(look(false, None), 1000), [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)]);
    assert_eq!(hold.retake_due(look(false, None), 1000 + STAND_ASIDE_LIMIT - 1), [RoleAction::ArmRetake(1)]);
    assert_eq!(hold.retake_due(look(false, None), 1000 + STAND_ASIDE_LIMIT), [RoleAction::ArmRetake(STAND_ASIDE_LIMIT)], "no tray yet: wait more");
    assert_eq!(hold.retake_due(look(false, NEW_EXPLORER), 20_000), TAKEN);
    assert_eq!(hold.foreground_changed(look(true, NEW_EXPLORER), 21_000), [RoleAction::ArmRechecks], "held beside the new tray");
}

#[test]
fn a_change_to_explorer_s_taskbar_looks_again_and_twice_more() {
    let mut hold = held();
    assert_eq!(hold.foreground_changed(look(false, EXPLORER), 50), [RoleAction::Raise, RoleAction::ArmRechecks]);
    assert_eq!(hold.recheck(look(false, EXPLORER), 150), [RoleAction::Raise], "Explorer climbed back after the first look");
}

#[test]
fn explorer_reordering_its_windows_while_held_looks_again() {
    let mut hold = held();
    assert_eq!(hold.reordered(look(false, EXPLORER), 1000), [RoleAction::Raise, RoleAction::ArmRechecks], "Explorer's tray came first");
    assert_eq!(hold.reordered(look(true, EXPLORER), 1200), [RoleAction::ArmRechecks], "ours first: only the later looks");
}

#[test]
fn a_burst_of_reorders_looks_once_per_spacing_so_a_raise_never_loops() {
    let mut hold = held();
    assert_eq!(hold.reordered(look(false, EXPLORER), 1000), [RoleAction::Raise, RoleAction::ArmRechecks]);
    // Hexway's raise reorders the windows too; within the spacing nothing
    // more is asked, so no reorder answers a raise with a raise.
    assert!(hold.reordered(look(false, EXPLORER), 1000).is_empty());
    assert!(hold.reordered(look(false, EXPLORER), 1000 + REORDER_SPACING - 1).is_empty());
    assert_eq!(hold.reordered(look(false, EXPLORER), 1000 + REORDER_SPACING), [RoleAction::Raise, RoleAction::ArmRechecks]);
}

#[test]
fn a_reorder_or_a_missed_icon_while_not_held_does_nothing() {
    let mut released = RoleHold::default();
    assert!(released.reordered(look(false, EXPLORER), 0).is_empty());
    assert!(released.icon_missed(0).is_empty());
    let mut standing = held();
    standing.foreground_changed(look(false, None), 0);
    assert!(standing.reordered(look(false, EXPLORER), 500).is_empty(), "standing aside raises nothing");
    assert!(standing.icon_missed(500).is_empty());
}

#[test]
fn a_missed_icon_asks_the_apps_to_add_theirs_again_at_most_every_thirty_seconds() {
    let mut hold = held();
    assert_eq!(hold.icon_missed(5000), [RoleAction::Broadcast]);
    assert!(hold.icon_missed(5000 + REBROADCAST_SPACING - 1).is_empty());
    assert_eq!(hold.icon_missed(5000 + REBROADCAST_SPACING), [RoleAction::Broadcast]);
}
