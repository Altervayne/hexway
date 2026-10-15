//! The badge book's grace after a re-ask: what the apps send again is kept,
//! what they do not is dropped at 2000 ms, a second re-ask restarts it, and
//! a window born in it stays.

use super::badge_tests::{WINDOW, after, overlay, overlay_of, progress_of, send, state, value};
use crate::tray::{BadgeChange, ProgressState, REPLAY_GRACE};

use ProgressState::{Normal, Paused};

#[test]
fn a_re_ask_keeps_what_is_sent_again_and_drops_what_is_not() {
    let mut book = after(&[overlay(WINDOW, 5), value(WINDOW, 9), overlay(0x200, 6)]);
    assert_eq!(book.begin_replay(1000), REPLAY_GRACE);
    send(&mut book, overlay(WINDOW, 7)).expect("sent again");
    send(&mut book, value(WINDOW, 9)).expect("sent again");
    book.take_change();
    assert_eq!(book.end_replay(1000 + REPLAY_GRACE), None);
    assert_eq!((overlay_of(&book, WINDOW), progress_of(&book, WINDOW)), (Some(7), Some((Normal, Some(9)))));
    assert!(overlay_of(&book, 0x200).is_none() && book.records().len() == 1, "not sent again: gone");
    assert_eq!(book.take_change(), Some(BadgeChange { born: false, overlay: true }));
}

#[test]
fn an_overlay_sent_again_stays_while_its_progress_not_sent_goes() {
    let mut book = after(&[overlay(WINDOW, 5), state(WINDOW, Some(Paused)), value(WINDOW, 9)]);
    book.begin_replay(0);
    send(&mut book, overlay(WINDOW, 5)).expect("sent again");
    book.end_replay(REPLAY_GRACE);
    assert_eq!((overlay_of(&book, WINDOW), progress_of(&book, WINDOW)), (Some(5), None));
}

#[test]
fn a_value_or_a_state_alone_confirms_the_progress() {
    for again in [value(WINDOW, 9), state(WINDOW, Some(Paused))] {
        let mut book = after(&[state(WINDOW, Some(Paused)), value(WINDOW, 9)]);
        book.begin_replay(0);
        send(&mut book, again).expect("sent again");
        book.end_replay(REPLAY_GRACE);
        assert_eq!(progress_of(&book, WINDOW), Some((Paused, Some(9))), "{again:?}");
    }
}

#[test]
fn a_clear_during_the_grace_stays_cleared_and_a_window_born_in_it_stays() {
    let mut book = after(&[overlay(WINDOW, 5), value(WINDOW, 9)]);
    book.begin_replay(0);
    send(&mut book, overlay(WINDOW, 0)).expect("cleared");
    send(&mut book, value(WINDOW, 9)).expect("sent again");
    send(&mut book, overlay(0x300, 4)).expect("born in the grace");
    book.end_replay(REPLAY_GRACE);
    assert_eq!(overlay_of(&book, WINDOW), None);
    assert_eq!(progress_of(&book, WINDOW), Some((Normal, Some(9))));
    assert_eq!(overlay_of(&book, 0x300), Some(4));
}

#[test]
fn the_grace_ends_at_2000_ms_not_before() {
    let mut book = after(&[overlay(WINDOW, 5)]);
    book.begin_replay(0);
    assert_eq!(book.end_replay(1999), Some(1), "a timer that came early");
    assert_eq!(overlay_of(&book, WINDOW), Some(5));
    assert_eq!(book.end_replay(2000), None);
    assert!(book.records().is_empty());
    assert_eq!(book.end_replay(5000), None, "no grace runs");
}

#[test]
fn a_second_re_ask_during_the_grace_restarts_it() {
    let mut book = after(&[overlay(WINDOW, 5), overlay(0x200, 6)]);
    book.begin_replay(0);
    send(&mut book, overlay(WINDOW, 5)).expect("sent in the first round");
    book.begin_replay(1000);
    send(&mut book, overlay(0x200, 6)).expect("sent in the second round");
    assert_eq!(book.end_replay(2000), Some(1000), "the first round's end passed with nothing dropped");
    assert_eq!(book.records().len(), 2);
    book.end_replay(3000);
    assert_eq!((overlay_of(&book, WINDOW), overlay_of(&book, 0x200)), (None, Some(6)), "only the second round counts");
}

#[test]
fn the_first_take_needs_no_grace_and_each_round_counts_from_its_own_start() {
    let mut book = after(&[overlay(WINDOW, 5)]);
    assert_eq!(book.end_replay(10_000), None);
    assert_eq!(overlay_of(&book, WINDOW), Some(5));
    book.begin_replay(20_000);
    book.end_replay(22_000);
    send(&mut book, overlay(WINDOW, 8)).expect("set after the round");
    book.begin_replay(30_000);
    send(&mut book, overlay(WINDOW, 8)).expect("sent again");
    book.end_replay(32_000);
    assert_eq!(overlay_of(&book, WINDOW), Some(8));
}


#[test]
fn each_ask_begins_a_round_the_book_sends_out_and_only_a_re_ask_holds_a_grace() {
    let mut book = after(&[overlay(WINDOW, 5)]);
    book.take_change();
    let first = book.round();
    book.begin_round();
    assert_eq!(book.round(), first + 1);
    assert_eq!(book.take_change(), Some(BadgeChange::default()), "it goes out at once");
    assert_eq!(book.end_replay(1_000_000), None, "no grace runs");
    assert_eq!(overlay_of(&book, WINDOW), Some(5), "nothing is dropped after a first ask");
    book.begin_replay(0);
    assert_eq!(book.round(), first + 2);
    assert_eq!(book.take_change(), Some(BadgeChange::default()));
}
