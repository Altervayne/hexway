//! An overlay's description: kept with the overlay it follows, gone with the
//! next icon or the overlay's clear, refused for a window with no overlay.

use super::badge_tests::{WINDOW, after, overlay, send};
use crate::tray::{BadgeBook, ProcessStamp, Refusal};
use crate::ui::copy::ShownText;

fn owner(window: isize) -> Option<ProcessStamp> {
    (window != 0).then_some(ProcessStamp { id: 10, started: 1 })
}

fn words(book: &BadgeBook<u32>) -> Option<String> {
    let record = book.records().iter().find(|record| record.window == WINDOW)?;
    record.overlay.as_ref()?.description.as_ref().map(|text| text.as_str().to_owned())
}

#[test]
fn a_description_follows_its_overlay_and_goes_with_the_next_icon() {
    let mut book = after(&[overlay(WINDOW, 7)]);
    book.take_change();
    book.describe(WINDOW, Some(ShownText::clean("3 unread messages")), &owner).expect("kept");
    assert_eq!(words(&book).as_deref(), Some("3 unread messages"));
    assert!(book.take_change().is_some(), "the bar hears of it");
    book.describe(WINDOW, Some(ShownText::clean("3 unread messages")), &owner).expect("kept");
    assert!(book.take_change().is_none(), "the same words change nothing");
    send(&mut book, overlay(WINDOW, 8)).expect("taken");
    assert_eq!(words(&book), None, "a new icon starts with no words");
    book.describe(WINDOW, Some(ShownText::clean("4 unread messages")), &owner).expect("kept");
    book.describe(WINDOW, None, &owner).expect("cleared");
    assert_eq!(words(&book), None);
}

#[test]
fn a_description_with_no_overlay_to_follow_is_refused_and_a_clear_is_no_change() {
    let mut book = after(&[]);
    assert_eq!(book.describe(WINDOW, Some(ShownText::clean("words")), &owner), Err(Refusal::BadgeWindow));
    assert_eq!(book.take_tally().count(Refusal::BadgeWindow), 1);
    assert_eq!(book.describe(WINDOW, None, &owner), Ok(()));
    assert!(book.records().is_empty());
    let mut other = after(&[overlay(WINDOW, 7)]);
    let reused = |_: isize| Some(ProcessStamp { id: 99, started: 2 });
    assert_eq!(other.describe(WINDOW, Some(ShownText::clean("words")), &reused), Err(Refusal::BadgeWindow), "another process now");
}
