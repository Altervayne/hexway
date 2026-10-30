//! The badge book: the taskbar's progress rules in either order, a record
//! with nothing left removed at once, which changes reach the bar, the caps
//! that only new windows meet, and a new process behind the same bits.

use crate::tray::{
    BadgeBook, BadgeChange, BadgeMessage, MOST_BADGES, MOST_BADGES_PER_PROCESS, ProcessStamp, Progress, ProgressState,
    Refusal,
};

const APP: ProcessStamp = ProcessStamp { id: 10, started: 1 };
const OTHER: ProcessStamp = ProcessStamp { id: 20, started: 2 };
pub(super) const WINDOW: isize = 0x100;

/// Windows below 0x1000 belong to `APP`, the rest to `OTHER`.
fn owner(window: isize) -> Option<ProcessStamp> {
    match window {
        0 => None,
        1..0x1000 => Some(APP),
        _ => Some(OTHER),
    }
}

fn copy(icon: u32) -> Option<u32> {
    (icon != 0xDEAD).then_some(icon)
}

pub(super) fn send(book: &mut BadgeBook<u32>, message: BadgeMessage) -> Result<(), Refusal> {
    book.receive(message, &owner, &mut copy)
}

pub(super) fn overlay(window: isize, icon: u32) -> BadgeMessage {
    BadgeMessage::Overlay { window, icon }
}

pub(super) fn state(window: isize, state: Option<ProgressState>) -> BadgeMessage {
    BadgeMessage::ProgressState { window, state }
}

pub(super) fn value(window: isize, value: u16) -> BadgeMessage {
    BadgeMessage::ProgressValue { window, value }
}

/// The progress `WINDOW` shows, as its state and value.
pub(super) fn progress_of(book: &BadgeBook<u32>, window: isize) -> Option<(ProgressState, Option<u16>)> {
    let record = book.records().iter().find(|record| record.window == window)?;
    record.progress.map(|Progress { state, value, .. }| (state, value))
}

pub(super) fn overlay_of(book: &BadgeBook<u32>, window: isize) -> Option<u32> {
    book.records().iter().find(|record| record.window == window)?.overlay.as_ref().map(|overlay| overlay.picture)
}

pub(super) fn after(messages: &[BadgeMessage]) -> BadgeBook<u32> {
    let mut book = BadgeBook::default();
    for message in messages {
        send(&mut book, *message).expect("taken");
    }
    book
}

use ProgressState::{Error, Indeterminate, Normal, Paused};

#[test]
fn a_value_with_no_state_is_normal_and_a_state_keeps_the_value_in_either_order() {
    assert_eq!(progress_of(&after(&[value(WINDOW, 19660)]), WINDOW), Some((Normal, Some(19660))));
    for shown in [Normal, Error, Paused] {
        let state_first = after(&[state(WINDOW, Some(shown)), value(WINDOW, 100)]);
        let value_first = after(&[value(WINDOW, 100), state(WINDOW, Some(shown))]);
        assert_eq!(progress_of(&state_first, WINDOW), Some((shown, Some(100))), "{shown:?} then a value");
        assert_eq!(progress_of(&value_first, WINDOW), Some((shown, Some(100))), "a value then {shown:?}");
    }
    assert_eq!(progress_of(&after(&[state(WINDOW, Some(Paused))]), WINDOW), Some((Paused, None)), "a state alone has no value");
}

#[test]
fn a_value_while_indeterminate_turns_it_normal_and_indeterminate_after_a_value_keeps_it() {
    let indeterminate_first = after(&[state(WINDOW, Some(Indeterminate)), value(WINDOW, 500)]);
    assert_eq!(progress_of(&indeterminate_first, WINDOW), Some((Normal, Some(500))));
    let value_first = after(&[value(WINDOW, 500), state(WINDOW, Some(Indeterminate))]);
    assert_eq!(progress_of(&value_first, WINDOW), Some((Indeterminate, Some(500))));
    let paused = after(&[state(WINDOW, Some(Paused)), value(WINDOW, 7), value(WINDOW, 8)]);
    assert_eq!(progress_of(&paused, WINDOW), Some((Paused, Some(8))), "a value while paused stays paused");
}

#[test]
fn the_none_state_removes_the_progress_and_its_value_in_either_order() {
    let removed = after(&[value(WINDOW, 9), state(WINDOW, None)]);
    assert!(removed.records().is_empty(), "a record with neither part is removed at once");
    let none_first = after(&[state(WINDOW, None), value(WINDOW, 9)]);
    assert_eq!(progress_of(&none_first, WINDOW), Some((Normal, Some(9))));
    let restarted = after(&[value(WINDOW, 9), state(WINDOW, None), state(WINDOW, Some(Normal))]);
    assert_eq!(progress_of(&restarted, WINDOW), Some((Normal, None)), "the old value went with the progress");
    let kept = after(&[overlay(WINDOW, 5), value(WINDOW, 9), state(WINDOW, None)]);
    assert_eq!((overlay_of(&kept, WINDOW), progress_of(&kept, WINDOW)), (Some(5), None), "the overlay keeps the record");
    let cleared = after(&[overlay(WINDOW, 5), overlay(WINDOW, 0)]);
    assert!(cleared.records().is_empty());
}

#[test]
fn a_clear_for_a_window_with_no_record_makes_none_and_changes_nothing() {
    let mut book = after(&[overlay(WINDOW, 0), state(WINDOW, None)]);
    assert!(book.records().is_empty());
    assert_eq!(book.take_change(), None);
}

#[test]
fn an_unreadable_icon_is_a_clear_and_is_counted() {
    let mut book = after(&[overlay(WINDOW, 5), value(WINDOW, 1)]);
    send(&mut book, overlay(WINDOW, 0xDEAD)).expect("taken as a clear");
    assert_eq!(overlay_of(&book, WINDOW), None);
    assert_eq!(book.take_tally().count(Refusal::Overlay), 1);
}

#[test]
fn a_window_with_no_live_process_is_refused_and_counted() {
    let mut book = BadgeBook::<u32>::default();
    assert_eq!(send(&mut book, value(0, 1)), Err(Refusal::BadgeWindow));
    assert_eq!(book.take_tally().count(Refusal::BadgeWindow), 1);
}

#[test]
fn the_first_badge_of_a_window_is_born_and_later_changes_are_not() {
    let mut book = after(&[value(WINDOW, 1)]);
    assert_eq!(book.take_change(), Some(BadgeChange { born: true, overlay: false }));
    send(&mut book, overlay(WINDOW, 3)).expect("taken");
    assert_eq!(book.take_change(), Some(BadgeChange { born: false, overlay: true }));
    send(&mut book, value(WINDOW, 1)).expect("taken");
    assert_eq!(book.take_change(), None, "the same progress again changes nothing");
}

#[test]
fn removing_the_progress_is_no_overlay_change() {
    let mut book = after(&[overlay(WINDOW, 5), value(WINDOW, 9)]);
    book.take_change();
    send(&mut book, state(WINDOW, None)).expect("taken");
    assert_eq!(book.take_change(), Some(BadgeChange { born: false, overlay: false }));
    let mut alone = after(&[value(WINDOW, 9)]);
    alone.take_change();
    send(&mut alone, state(WINDOW, None)).expect("taken");
    assert_eq!(alone.take_change(), Some(BadgeChange { born: false, overlay: false }), "the record goes with it");
}

#[test]
fn clearing_an_overlay_a_window_never_had_changes_nothing() {
    let mut book = after(&[value(WINDOW, 9)]);
    book.take_change();
    let sequence = |book: &BadgeBook<u32>| book.records()[0].progress.map(|progress| progress.sequence);
    let before = sequence(&book);
    send(&mut book, overlay(WINDOW, 0)).expect("taken");
    assert_eq!(book.take_change(), None, "nothing to publish");
    send(&mut book, value(WINDOW, 10)).expect("taken");
    assert_eq!(sequence(&book), before.map(|before| before + 1), "the clear took no sequence");
}

#[test]
fn every_change_takes_a_newer_sequence() {
    let book = after(&[overlay(WINDOW, 1), overlay(0x200, 2), value(WINDOW, 3)]);
    let sequence = |window: isize| book.records().iter().find(|record| record.window == window).and_then(|record| record.overlay.as_ref()).map(|overlay| overlay.sequence);
    assert!(sequence(0x200) > sequence(WINDOW));
    let progress = book.records()[0].progress.map(|progress| progress.sequence);
    assert!(progress > sequence(0x200));
}

#[test]
fn a_33rd_window_of_one_process_is_refused_and_a_257th_overall() {
    let mut book = BadgeBook::<u32>::default();
    for window in 1..=MOST_BADGES_PER_PROCESS as isize {
        send(&mut book, value(window, 1)).expect("within the process cap");
    }
    assert_eq!(send(&mut book, value(0x999, 1)), Err(Refusal::Flood));
    assert_eq!(book.take_tally().count(Refusal::Flood), 1);
    send(&mut book, value(1, 2)).expect("an update always passes");
    send(&mut book, overlay(2, 7)).expect("so does a new part of a held record");
    send(&mut book, overlay(0x999, 0)).expect("a clear for a new window makes no record and is no flood");
    send(&mut book, state(3, None)).expect("emptying a record frees its room");
    send(&mut book, value(0x999, 1)).expect("room again");
    let mut full = BadgeBook::<u32>::default();
    let many = |window: isize| Some(ProcessStamp { id: window as u32, started: 1 });
    for window in 1..=MOST_BADGES as isize {
        full.receive(value(window, 1), &many, &mut copy).expect("within the book cap");
    }
    assert_eq!(full.receive(value(0x5000, 1), &many, &mut copy), Err(Refusal::Flood));
    full.receive(value(1, 9), &many, &mut copy).expect("an update at the cap");
}

#[test]
fn dead_records_are_pruned_before_the_caps_refuse() {
    let mut book = BadgeBook::<u32>::default();
    for window in 1..=MOST_BADGES_PER_PROCESS as isize {
        send(&mut book, value(window, 1)).expect("within the cap");
    }
    let one_gone = |window: isize| if window == 1 { None } else { owner(window) };
    book.receive(value(0x999, 1), &one_gone, &mut copy).expect("the dead window made room");
    assert_eq!(book.records().len(), MOST_BADGES_PER_PROCESS);
}

#[test]
fn a_new_process_behind_the_same_bits_replaces_the_record() {
    let mut book = after(&[overlay(WINDOW, 5), value(WINDOW, 9)]);
    let reused = |_: isize| Some(OTHER);
    book.receive(value(WINDOW, 1), &reused, &mut copy).expect("taken");
    let record = &book.records()[0];
    assert_eq!((record.process, record.overlay.is_none(), progress_of(&book, WINDOW)), (OTHER, true, Some((Normal, Some(1)))));
    assert_eq!(book.records().len(), 1);
}

#[test]
fn pruning_removes_records_whose_window_is_gone() {
    let mut book = after(&[overlay(WINDOW, 5), overlay(0x200, 6)]);
    book.take_change();
    let one_gone = |window: isize| if window == WINDOW { None } else { owner(window) };
    assert!(book.prune(&one_gone));
    assert_eq!(book.records().len(), 1);
    assert!(book.take_change().is_some());
    assert!(!book.prune(&owner));
}

#[test]
fn a_hidden_window_keeps_its_badge_until_it_dies_and_a_reused_handle_loses_it() {
    // A hidden window still names a live process, so its record stays.
    let mut book = after(&[overlay(WINDOW, 5), state(0x200, Some(Normal)), overlay(0x300, 7)]);
    assert!(!book.prune(&owner), "hidden windows are alive");
    assert_eq!(overlay_of(&book, WINDOW), Some(5));
    let dying = |window: isize| match window {
        WINDOW => None,
        0x300 => Some(OTHER),
        _ => owner(window),
    };
    book.take_change();
    assert!(book.prune(&dying));
    let left: Vec<isize> = book.records().iter().map(|record| record.window).collect();
    assert_eq!(left, [0x200], "the dead window and the reused handle are gone");
}
