//! The clipboard's follow of a document, on an injected clock and a fake
//! clipboard: when an edit is taken, the sequence guard, what a copy came
//! to, and the follows under way one behind another. The real clipboard is
//! never touched.

use super::super::history::EntryFollow;
use super::follow_flight::{Flight, Stage, landing, settle};
use super::follow_state::{ClipboardFollow, FOLLOW_IDLE, FOLLOW_IDLE_TILED, FollowCopy, FollowWhen, Shown, follow_copy};
use super::noting::Kept;
use super::outside::Outside;
use crate::config::module_history::{EditedFacts, EntryId};
use crate::platform::{CopyFailure, ImagePixels};
use crate::screen_tools::{Document, VirtualRect};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HELD: u32 = 40;

/// A document, and the same one cropped to `right` pixels across: a new
/// state of its history.
fn cropped(document: &mut Document, right: i32) -> Shown {
    document.set_crop(Some(VirtualRect { left: 0, top: 0, right, bottom: 8 })).expect("cropped");
    Shown::of(document)
}

/// A clipboard holding the capture of a fresh document, under `HELD`.
fn holding() -> (Document, ClipboardFollow) {
    let document = Document::new(10, 8).expect("a document");
    let mut follow = ClipboardFollow::new(1, Shown::of(&document));
    follow.copied(FollowCopy::Copied(HELD), None);
    (document, follow)
}

#[test]
fn an_edit_is_taken_once_it_has_rested_a_second_and_a_newer_edit_waits_again() {
    let (mut document, mut follow) = holding();
    let start = Instant::now();
    let at = |millis: u64| FollowWhen::Idle { now: start + Duration::from_millis(millis), rest: FOLLOW_IDLE };
    assert_eq!(follow.due(at(5_000), HELD), None, "nothing was edited");
    assert!(follow.see(cropped(&mut document, 9), start), "the timer starts");
    assert_eq!(follow.due(at(999), HELD), None);
    assert!(follow.see(cropped(&mut document, 7), start + Duration::from_millis(800)), "a newer edit");
    assert_eq!(follow.due(at(1_000), HELD), None, "the newer edit has not rested");
    assert!(!follow.see(Shown::of(&document), start + Duration::from_millis(1_500)), "unchanged: no restart");
    assert_eq!(follow.due(at(1_800), HELD), Some(HELD), "a second after the last edit");
    assert_eq!(follow.due(at(9_000), HELD), None, "one follow at a time");
    follow.copied(FollowCopy::Copied(HELD + 1), Some(Shown::of(&document)));
    assert!(!follow.waits(), "the clipboard holds the document");
    assert_eq!(FOLLOW_IDLE, Duration::from_secs(1));
    follow.see(cropped(&mut document, 3), start);
    let tiled = |millis: u64| FollowWhen::Idle { now: start + Duration::from_millis(millis), rest: FOLLOW_IDLE_TILED };
    assert_eq!(follow.due(tiled(2_999), HELD + 1), None, "a picture drawn in tiles rests three seconds");
    assert_eq!(follow.due(tiled(3_000), HELD + 1), Some(HELD + 1));
}

#[test]
fn going_behind_and_closing_take_an_edit_at_once_and_undo_back_to_the_copy_takes_nothing() {
    let (mut document, mut follow) = holding();
    let now = Instant::now();
    let opened = Shown::of(&document);
    follow.see(cropped(&mut document, 9), now);
    assert_eq!(follow.due(FollowWhen::Deactivated, HELD), Some(HELD));
    follow.copied(FollowCopy::Failed, None);
    assert_eq!(follow.due(FollowWhen::Closing, HELD), Some(HELD), "a failed copy is tried again");
    let copied = Shown::of(&document);
    follow.copied(FollowCopy::Copied(HELD), Some(copied.clone()));
    assert!(follow.see(opened, now), "undone back to the capture: it waits again");
    assert!(!follow.see(copied, now), "redone to what the clipboard holds: nothing waits");
    let (_, mut fresh) = holding();
    assert_eq!(fresh.due(FollowWhen::Closing, HELD), None, "nothing edited: nothing to take");
}

#[test]
fn a_clipboard_another_program_took_is_let_go_for_good() {
    let (mut document, mut follow) = holding();
    follow.see(cropped(&mut document, 9), Instant::now());
    assert_eq!(follow.due(FollowWhen::Closing, HELD + 3), None, "the sequence moved");
    assert_eq!(follow.due(FollowWhen::Closing, HELD), None, "and it is never taken back");
    assert!(!follow.waits());
    follow.copied(FollowCopy::Copied(HELD + 9), Some(Shown::of(&document)));
    follow.see(cropped(&mut document, 5), Instant::now());
    assert_eq!(follow.due(FollowWhen::Closing, HELD + 9), Some(HELD + 9), "a copy the person asked for holds it again");
    let (mut document, mut follow) = holding();
    follow.see(cropped(&mut document, 9), Instant::now());
    assert_eq!(follow.due(FollowWhen::Closing, HELD), Some(HELD));
    follow.copied(FollowCopy::Taken, None);
    assert!(!follow.waits(), "taken right before the copy: let go");
}

#[test]
fn the_copy_runs_only_while_the_clipboard_still_holds_the_editor_image() {
    let copies = Cell::new(0);
    let copy = |result: Result<(), CopyFailure>| {
        copies.set(copies.get() + 1);
        result
    };
    assert_eq!(follow_copy(HELD, || HELD + 1, || copy(Ok(()))), FollowCopy::Taken);
    assert_eq!(copies.get(), 0, "never copied over another program's");
    let sequence = Cell::new(HELD);
    let copied = follow_copy(HELD, || sequence.get(), || {
        sequence.set(HELD + 1);
        copy(Ok(()))
    });
    assert_eq!(copied, FollowCopy::Copied(HELD + 1), "the number after its own copy");
    assert_eq!(follow_copy(HELD, || HELD, || copy(Err(CopyFailure::Busy))), FollowCopy::Failed);
    assert_eq!(copies.get(), 2);
}

/// A follow of editor 1's document as `shown`, at `stage`, while the
/// clipboard holds `held`.
fn flight(held: u32, shown: Shown, stage: Stage) -> Flight {
    let area = VirtualRect { left: 0, top: 0, right: 10, bottom: 8 };
    let mut flight = Flight::new(1, held, (shown, area));
    flight.stage = stage;
    flight
}

fn image() -> ImagePixels {
    ImagePixels::new(1, 1, vec![0; 4]).expect("an image")
}

#[test]
fn a_close_while_a_follow_is_asked_follows_again_behind_it_and_the_last_image_lands_last() {
    let (mut document, mut follow) = holding();
    let older = cropped(&mut document, 9);
    follow.see(older.clone(), Instant::now());
    assert_eq!(follow.due(FollowWhen::Deactivated, HELD), Some(HELD), "the older edit is on its way");
    let last = cropped(&mut document, 5);
    follow.see(last.clone(), Instant::now());
    assert_eq!(follow.due(FollowWhen::Closing, HELD), None, "asked: no second follow through due");
    assert_eq!(follow.held(), Some(HELD), "the close follows behind it under the number held");
    let mut flights = vec![flight(HELD, older, Stage::Copying), flight(HELD, last.clone(), Stage::Encoding(image()))];
    flights.remove(0);
    assert_eq!(settle(&mut flights, 1, FollowCopy::Copied(HELD + 1)), None, "the last is still encoding");
    assert_eq!(flights[0].held, HELD + 1, "it copies under the number the older copy left");
    let mut ahead = vec![flight(HELD, last.clone(), Stage::Copying), flight(HELD, last, Stage::Encoded(image(), Arc::from(vec![1u8])))];
    ahead.remove(0);
    assert_eq!(settle(&mut ahead, 1, FollowCopy::Copied(HELD + 2)), Some(0), "encoded: it goes once the copy ahead landed");
    assert_eq!(settle(&mut ahead, 1, FollowCopy::Taken), None);
    assert!(ahead.is_empty(), "another program took the clipboard: every follow behind lets go");
}

#[test]
fn a_failed_follow_lets_go_and_the_clipboard_follows_again_on_the_next_edit() {
    let (mut document, mut follow) = holding();
    follow.see(cropped(&mut document, 9), Instant::now());
    assert_eq!(follow.due(FollowWhen::Deactivated, HELD), Some(HELD));
    let mut flights = vec![flight(HELD, Shown::of(&document), Stage::Encoded(image(), Arc::from(vec![1u8])))];
    assert_eq!(settle(&mut flights, 1, FollowCopy::Failed), Some(0), "a failure ahead lets the next one go on");
    assert_eq!(flights[0].held, HELD, "under the number still held");
    follow.copied(FollowCopy::Failed, None);
    assert_eq!(follow.due(FollowWhen::Deactivated, HELD), Some(HELD), "no longer asked: it follows again");
    follow.copied(FollowCopy::Copied(HELD + 1), Some(Shown::of(&document)));
    follow.see(cropped(&mut document, 4), Instant::now());
    assert_eq!(follow.due(FollowWhen::Closing, HELD + 1), Some(HELD + 1), "and on the edit after");
}

#[test]
fn a_clipboard_only_entry_keeps_an_image_only_once_the_clipboard_took_it() {
    let shown = Shown::of(&Document::new(10, 8).expect("a document"));
    let entry = EntryFollow {
        folder: PathBuf::from(r"C:\History"),
        id: EntryId::from_parts(1_700_000_000, 5, 1).expect("in range"),
        was: EditedFacts { file: None, size: (10, 8), rev: 0, at: None },
    };
    let kept = || Some(Kept { entry: entry.clone(), image: image(), png: Arc::from(vec![1u8]) });
    let taken = landing(1, FollowCopy::Taken, shown.clone(), kept());
    assert!(matches!(taken[..], [(1, Outside::Landed(FollowCopy::Taken, _))]), "another program's copy: nothing kept");
    let failed = landing(1, FollowCopy::Failed, shown.clone(), kept());
    assert!(matches!(failed[..], [(1, Outside::Landed(FollowCopy::Failed, _))]));
    let copied = landing(1, FollowCopy::Copied(HELD), shown, kept());
    assert!(matches!(copied[..], [(1, Outside::Kept(_)), (1, Outside::Landed(FollowCopy::Copied(HELD), _))]), "kept, then landed");
}

#[test]
fn a_follow_drawing_an_older_document_starts_again_on_a_newer_edit() {
    let mut document = Document::new(10, 8).expect("a document");
    let older = cropped(&mut document, 9);
    let area = VirtualRect { left: 0, top: 0, right: 10, bottom: 8 };
    let mut drawing = Flight::new(1, HELD, (older.clone(), area));
    assert!(!drawing.restart(&older, area), "the same document draws on");
    let newer = cropped(&mut document, 6);
    assert!(drawing.restart(&newer, area), "a newer edit starts it again");
    assert!(drawing.shown.same(&newer) && drawing.flattening());
    let mut encoding = flight(HELD, older, Stage::Encoding(image()));
    assert!(!encoding.restart(&newer, area), "a drawing already whole goes on; the clipboard follows the newer edit after it");
}
