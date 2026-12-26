//! The watch's loop on a fake clipboard: what an excluded copy reaches, how
//! long the clipboard stays open, and what a change in the middle of a look
//! does.

// -- Std Imports --
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::fake_clipboard::{Call, FakeClipboard};
use super::loop_script::{HELD, NOTEPAD, Step, VAULT, changed, excluding, keeping_all, quiet, watch, watch_one};
use super::source::{ClipboardFormat, Marker};
use super::watch_loop::Woken;
use super::{Shared, WatchRules};

fn milliseconds(waits: &[u64]) -> Vec<Option<Duration>> {
    waits.iter().map(|wait| Some(Duration::from_millis(*wait))).collect()
}

#[test]
fn a_copy_is_opened_read_and_closed_once_then_handed_over() {
    let clipboard = FakeClipboard::with_text("a b");
    clipboard.own(1, NOTEPAD);
    let watched = watch_one(keeping_all(), &clipboard);
    assert_eq!(clipboard.calls(), [Call::Open, Call::Read(ClipboardFormat::Text, 2000), Call::Close]);
    assert_eq!((watched.captures.len(), watched.wakes), (1, 1));
    assert_eq!(watched.captures[0].source.as_deref(), Some("notepad.exe"), "a file name, never a path");
    assert_eq!(watched.captures[0].formats[0].bytes, b"a\0 \0b\0");
}

#[test]
fn a_copy_left_out_reaches_no_open_no_read_and_nobody() {
    let owned = FakeClipboard::with_text("secret");
    owned.own(1, VAULT);
    let in_front = FakeClipboard::with_text("secret");
    *in_front.front.borrow_mut() = Some(VAULT.to_owned());
    let marked_vault = FakeClipboard::with_text("secret").marked(Marker::MonitorsExcluded, None);
    marked_vault.own(1, VAULT);
    for (rules, clipboard) in [
        (excluding(), owned),
        (excluding(), in_front),
        (WatchRules { paused: true, ..keeping_all() }, FakeClipboard::with_text("secret")),
        (excluding(), marked_vault),
    ] {
        let watched = watch_one(rules, &clipboard);
        assert_eq!(clipboard.calls(), []);
        assert_eq!((watched.captures.len(), watched.wakes), (0, 0));
    }
}

#[test]
fn a_copy_its_own_program_keeps_out_is_said_to_be_without_a_look_inside() {
    for marker in [Marker::MonitorsExcluded, Marker::ViewersIgnored] {
        let clipboard = FakeClipboard::with_text("secret").marked(marker, Some(1));
        let watched = watch_one(keeping_all(), &clipboard);
        assert_eq!(clipboard.calls(), []);
        assert_eq!((watched.captures.len(), watched.wakes, watched.withheld), (0, 1, true));
    }
    let own = FakeClipboard::with_text("a search").marked(Marker::MonitorsExcluded, None);
    own.own(1, NOTEPAD);
    if let Some(owner) = own.owner.borrow_mut().as_mut() {
        owner.process = std::process::id();
    }
    let watched = watch_one(keeping_all(), &own);
    assert_eq!((watched.captures.len(), watched.wakes, watched.withheld), (0, 0, false), "copied from a field of Hexway's");
}

#[test]
fn a_history_marker_is_the_only_thing_read_of_a_copy_it_keeps_out() {
    for value in [Some(0), None] {
        let clipboard = FakeClipboard::with_text("secret").marked(Marker::HistoryAllowed, value);
        let watched = watch_one(keeping_all(), &clipboard);
        assert_eq!(clipboard.calls(), [Call::Open, Call::MarkerValue(Marker::HistoryAllowed), Call::Close]);
        assert_eq!((watched.captures.len(), watched.wakes, watched.withheld), (0, 1, true));
    }
    let clipboard = FakeClipboard::with_text("a").marked(Marker::HistoryAllowed, Some(1));
    assert_eq!(watch_one(keeping_all(), &clipboard).captures.len(), 1);
}

#[test]
fn rules_nobody_can_read_record_nothing() {
    let shared = Shared::with_rules(keeping_all());
    let poisoned = Arc::clone(&shared);
    let _ = std::thread::spawn(move || {
        let _held = poisoned.rules.write();
        panic!("poisons the rules");
    })
    .join();
    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    assert!(watch(&shared, &clipboard, vec![changed(), quiet()]).captures.is_empty());
    assert_eq!(clipboard.calls(), []);
}

#[test]
fn a_program_hidden_during_the_burst_still_counts_as_in_front() {
    let clipboard = FakeClipboard::with_text("secret");
    clipboard.copy_anew();
    *clipboard.front.borrow_mut() = Some(VAULT.to_owned());
    let leaves: Step = (Woken::Changed, Box::new(|| *clipboard.front.borrow_mut() = Some(NOTEPAD.to_owned())));
    let shared = Shared::with_rules(excluding());
    assert!(watch(&shared, &clipboard, vec![changed(), leaves, quiet()]).captures.is_empty());
    assert_eq!(clipboard.calls(), []);
}

#[test]
fn a_copy_left_out_is_not_judged_again_once_its_program_is_gone() {
    let clipboard = FakeClipboard::with_text("secret");
    clipboard.copy_anew();
    *clipboard.front.borrow_mut() = Some(VAULT.to_owned());
    let later: Step = (Woken::Changed, Box::new(|| *clipboard.front.borrow_mut() = Some(NOTEPAD.to_owned())));
    let shared = Shared::with_rules(excluding());
    assert!(watch(&shared, &clipboard, vec![changed(), quiet(), later, quiet()]).captures.is_empty());
    assert_eq!(clipboard.calls(), []);
}

#[test]
fn what_the_clipboard_held_at_the_start_or_an_unreadable_number_is_never_read() {
    for number in [1, 0] {
        let clipboard = FakeClipboard::with_text("a");
        clipboard.sequence.set(number);
        let shared = Shared::with_rules(keeping_all());
        assert!(watch(&shared, &clipboard, vec![changed(), quiet()]).captures.is_empty());
        assert_eq!(clipboard.calls(), []);
    }
}

#[test]
fn a_burst_is_read_once_and_an_endless_one_is_read_all_the_same() {
    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    let shared = Shared::with_rules(keeping_all());
    let watched = watch(&shared, &clipboard, vec![changed(), changed(), changed(), quiet()]);
    assert_eq!(watched.captures.len(), 1);
    assert_eq!(watched.limits[..4], [vec![None], milliseconds(&[30, 30, 30])].concat());

    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    let endless = (0..40).map(|_| changed()).collect();
    assert_eq!(watch(&Shared::with_rules(keeping_all()), &clipboard, endless).captures.len(), 1);
}

#[test]
fn a_held_clipboard_is_tried_on_the_schedule_then_let_go() {
    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    *clipboard.refusals.borrow_mut() = vec![HELD; 6];
    let steps = vec![changed(), quiet(), quiet(), quiet(), quiet(), quiet(), quiet()];
    let watched = watch(&Shared::with_rules(keeping_all()), &clipboard, steps);
    assert_eq!(clipboard.calls(), [Call::Open; 6]);
    assert_eq!(watched.limits, [vec![None], milliseconds(&[30, 15, 30, 60, 120, 240]), vec![None]].concat());
    assert_eq!((watched.captures.len(), watched.dropped, watched.wakes), (0, 1, 1), "counted as lost");

    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    *clipboard.refusals.borrow_mut() = vec![HELD; 2];
    let steps = vec![changed(), quiet(), quiet(), changed()];
    let watched = watch(&Shared::with_rules(keeping_all()), &clipboard, steps);
    assert_eq!(watched.captures.len(), 1, "a change with the same number is the same copy, now closed");
}

#[test]
fn a_stop_between_two_tries_ends_the_watch() {
    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    *clipboard.refusals.borrow_mut() = vec![HELD; 6];
    watch(&Shared::with_rules(keeping_all()), &clipboard, vec![changed(), quiet(), quiet()]);
    assert_eq!(clipboard.calls(), [Call::Open; 2]);
}

#[test]
fn a_newer_copy_is_judged_afresh_before_anything_of_it_is_read() {
    // It comes between two tries.
    let clipboard = FakeClipboard::with_text("a");
    clipboard.copy_anew();
    *clipboard.refusals.borrow_mut() = vec![HELD];
    let secret = || {
        clipboard.copy_anew();
        clipboard.mark(Marker::MonitorsExcluded, None);
    };
    let steps = vec![changed(), quiet(), (Woken::Changed, Box::new(secret)), quiet()];
    assert!(watch(&Shared::with_rules(keeping_all()), &clipboard, steps).captures.is_empty());
    assert_eq!(clipboard.calls(), [Call::Open]);

    // It comes between the judging and the open.
    let mut clipboard = FakeClipboard::with_text("a");
    clipboard.on_open = Some(Box::new(|clipboard| {
        clipboard.copy_anew();
        clipboard.mark(Marker::MonitorsExcluded, None);
    }));
    clipboard.copy_anew();
    let steps = vec![changed(), quiet(), quiet()];
    assert!(watch(&Shared::with_rules(keeping_all()), &clipboard, steps).captures.is_empty());
    assert_eq!(clipboard.calls(), [Call::Open, Call::Close]);
}

#[test]
fn a_marker_added_without_a_new_number_is_seen_once_open() {
    let mut clipboard = FakeClipboard::with_text("secret");
    clipboard.on_open = Some(Box::new(|clipboard| clipboard.mark(Marker::MonitorsExcluded, None)));
    assert!(watch_one(keeping_all(), &clipboard).captures.is_empty());
    assert_eq!(clipboard.calls(), [Call::Open, Call::Close]);
}

#[test]
fn a_copy_rendered_as_it_is_read_is_not_read_twice() {
    let mut clipboard = FakeClipboard::with_text("a");
    clipboard.on_read = Some(Box::new(|clipboard| clipboard.sequence.set(clipboard.sequence.get() + 1)));
    clipboard.copy_anew();
    let steps = vec![changed(), quiet(), changed(), quiet()];
    assert_eq!(watch(&Shared::with_rules(keeping_all()), &clipboard, steps).captures.len(), 1);
}

#[test]
fn a_copy_with_nothing_the_history_reads_wakes_nobody() {
    let watched = watch_one(keeping_all(), &FakeClipboard::default().unreadable(ClipboardFormat::Text));
    assert_eq!((watched.captures.len(), watched.wakes), (0, 0));
}
