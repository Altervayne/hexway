//! Which window hides on an edge, as Hexway's tray answers it: only a bar of
//! Hexway's that pops out on that edge of that screen, never Explorer's
//! hidden taskbar; the plain query asks about the primary screen, the
//! extended one about the screen its rectangle names, and every other
//! appbar message is left to Explorer.

use crate::tray::{AppbarData, AutoHideSlot, appbar_copy, auto_hide_answer};

const LEFT: u32 = 0;
const TOP: u32 = 1;
const RIGHT: u32 = 2;
const BOTTOM: u32 = 3;
const GET_AUTO_HIDE_BAR: u32 = 7;
const GET_AUTO_HIDE_BAR_EX: u32 = 11;

const MAIN: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
const SIDE: (i32, i32, i32, i32) = (-1920, 0, 0, 1080);
const TALL: (i32, i32, i32, i32) = (1920, -360, 4480, 1080);

const MAIN_BAR: isize = 0x0003_0A2C;
const SIDE_BAR: isize = 0x0005_0B10;

/// The copy shell32 sends for `message` about `edge` of the screen `rect`.
fn query(message: u32, edge: u32, rect: (i32, i32, i32, i32)) -> Vec<u8> {
    let data = AppbarData { window: 0x0009_0001, callback: 0, edge, rect, lparam: 0 };
    appbar_copy(&data, message, 0, 0).to_vec()
}

fn ex(edge: u32, rect: (i32, i32, i32, i32), slots: &[AutoHideSlot]) -> Option<isize> {
    auto_hide_answer(&query(GET_AUTO_HIDE_BAR_EX, edge, rect), slots)
}

/// The main bar pops out at the bottom of the main screen, the side bar on
/// the left of the side screen; the tall screen has no bar of Hexway's.
fn popped_out() -> Vec<AutoHideSlot> {
    vec![
        AutoHideSlot { window: MAIN_BAR, edge: BOTTOM, screen: MAIN },
        AutoHideSlot { window: SIDE_BAR, edge: LEFT, screen: SIDE },
    ]
}

#[test]
fn docked_bars_leave_every_edge_of_every_screen_without_an_auto_hide_bar() {
    for screen in [MAIN, SIDE, TALL] {
        for edge in [LEFT, TOP, RIGHT, BOTTOM] {
            assert_eq!(ex(edge, screen, &[]), Some(0), "edge {edge} of {screen:?}");
        }
    }
    for edge in [LEFT, TOP, RIGHT, BOTTOM] {
        assert_eq!(auto_hide_answer(&query(GET_AUTO_HIDE_BAR, edge, (0, 0, 0, 0)), &[]), Some(0));
    }
}

#[test]
fn a_popped_out_bar_is_named_on_its_own_edge_of_its_own_screen_only() {
    let slots = popped_out();
    assert_eq!(ex(BOTTOM, MAIN, &slots), Some(MAIN_BAR));
    assert_eq!(ex(LEFT, SIDE, &slots), Some(SIDE_BAR));
    for edge in [LEFT, TOP, RIGHT] {
        assert_eq!(ex(edge, MAIN, &slots), Some(0), "edge {edge} of the main screen");
    }
    for edge in [TOP, RIGHT, BOTTOM] {
        assert_eq!(ex(edge, SIDE, &slots), Some(0), "edge {edge} of the side screen");
    }
    assert_eq!(ex(BOTTOM, SIDE, &slots), Some(0), "the main bar's edge, on another screen");
    for edge in [LEFT, TOP, RIGHT, BOTTOM] {
        assert_eq!(ex(edge, TALL, &slots), Some(0), "edge {edge} of a screen with no bar of Hexway's");
    }
}

#[test]
fn the_extended_query_finds_the_screen_from_the_middle_of_its_rectangle() {
    let slots = popped_out();
    assert_eq!(ex(BOTTOM, (0, 0, 1920, 1032), &slots), Some(MAIN_BAR), "the work area names the same screen");
    assert_eq!(ex(BOTTOM, (100, 100, 900, 700), &slots), Some(MAIN_BAR), "a window on the main screen");
    assert_eq!(ex(LEFT, (-1500, 200, -300, 900), &slots), Some(SIDE_BAR), "a window on the side screen");
    assert_eq!(ex(BOTTOM, (1800, 0, 2400, 600), &slots), Some(0), "a window mostly on the tall screen");
    assert_eq!(ex(BOTTOM, (0, 0, 0, 0), &slots), Some(MAIN_BAR), "an empty rectangle is the primary screen's origin");
}

#[test]
fn the_plain_query_asks_about_the_primary_screen_whatever_its_rectangle() {
    let slots = popped_out();
    assert_eq!(auto_hide_answer(&query(GET_AUTO_HIDE_BAR, BOTTOM, (0, 0, 0, 0)), &slots), Some(MAIN_BAR));
    assert_eq!(auto_hide_answer(&query(GET_AUTO_HIDE_BAR, BOTTOM, SIDE), &slots), Some(MAIN_BAR));
    assert_eq!(auto_hide_answer(&query(GET_AUTO_HIDE_BAR, LEFT, SIDE), &slots), Some(0), "the side bar is not on the primary");
}

#[test]
fn every_other_appbar_message_and_a_short_copy_go_to_explorer() {
    let slots = popped_out();
    for message in [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 12] {
        assert_eq!(auto_hide_answer(&query(message, BOTTOM, MAIN), &slots), None, "message {message}");
    }
    let whole = query(GET_AUTO_HIDE_BAR_EX, BOTTOM, MAIN);
    assert_eq!(auto_hide_answer(&whole[..43], &slots), None, "no whole message word");
    assert_eq!(auto_hide_answer(&[], &slots), None);
}

#[test]
fn screens_at_the_far_ends_of_the_coordinates_never_overflow() {
    let far = (i32::MAX - 100, i32::MAX - 100, i32::MAX, i32::MAX);
    let slots = [AutoHideSlot { window: MAIN_BAR, edge: TOP, screen: far }];
    assert_eq!(ex(TOP, far, &slots), Some(MAIN_BAR));
    assert_eq!(ex(TOP, (i32::MIN, i32::MIN, i32::MAX, i32::MAX), &slots), Some(0));
}
