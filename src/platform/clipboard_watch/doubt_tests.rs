//! Changes nobody can tell from a program closing: what the copy before them
//! came from, the kinds it was kept for and the marks on it still count.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::Ordering;

// -- Crate Imports --
use super::WatchRules;
use super::fake_clipboard::FakeClipboard;
use super::late_render_tests::{copied, moves, then, watch_over};
use super::look::MOST_PINGS;
use super::loop_script::{NOTEPAD, Step, VAULT, changed, excluding, keeping_all, quiet, watch};
use super::race_tests::{counts, paused, sets};
use super::source::{ClipboardFormat, Marker};
use super::watch_loop::Woken;
use super::Shared;

#[test]
fn a_copy_read_before_its_app_was_excluded_is_not_recorded_as_the_app_closes() {
    // Its window has lost the clipboard and is not gone yet. Its first owner
    // was another window, or the same all along.
    for helper_first in [false, true] {
        let clipboard = copied(NOTEPAD, NOTEPAD);
        clipboard.own(if helper_first { 1 } else { 2 }, NOTEPAD);
        let shared = Shared::with_rules(keeping_all());
        let owner = watch_over(&shared);
        let takes_over = then(|| clipboard.own(2, VAULT));
        let excluded: Step = (Woken::TimedOut, Box::new(|| {
            assert!(!owner.take_captures().captures.is_empty());
            owner.set_rules_at(excluding(), &|| clipboard.sequence.get());
        }));
        let closes = then(|| {
            clipboard.sequence.set(clipboard.sequence.get() + 5);
            *clipboard.owner.borrow_mut() = None;
            clipboard.silent.set(true);
            clipboard.answering.set(Some(1));
        });
        let steps =
            vec![changed(), takes_over, quiet(), moves(&clipboard, 1, NOTEPAD), quiet(), excluded, closes, quiet()];
        assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0), "helper first: {helper_first}");
    }
}

#[test]
fn a_copy_that_nobody_can_tell_from_a_closing_keeps_the_programs_in_front() {
    // The helper owns it still; the excluded app was in front at the copy.
    let clipboard = copied(r"C:\a\helper.exe", VAULT);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let excluded: Step = (Woken::TimedOut, Box::new(|| {
        assert_eq!(owner.take_captures().captures.len(), 1);
        owner.set_rules_at(excluding(), &|| clipboard.sequence.get());
        clipboard.silent.set(true);
    }));
    let steps = vec![changed(), quiet(), excluded, moves(&clipboard, 5, NOTEPAD), quiet()];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0));
}

#[test]
fn a_copy_left_out_in_doubt_still_belongs_to_its_program_as_that_closes() {
    let clipboard = copied(VAULT, NOTEPAD);
    let shared = Shared::with_rules(paused());
    let owner = watch_over(&shared);
    let busy = then(|| {
        clipboard.silent.set(true);
        clipboard.sequence.set(clipboard.sequence.get() + 5);
    });
    let closes = then(|| {
        *clipboard.owner.borrow_mut() = None;
        clipboard.sequence.set(clipboard.sequence.get() + 5);
    });
    let (resumed, excluded) = (sets(&owner, &clipboard, keeping_all()), sets(&owner, &clipboard, excluding()));
    let steps = vec![changed(), quiet(), resumed, busy, quiet(), excluded, closes, quiet()];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0));
}

#[test]
fn a_marked_copy_left_out_in_doubt_stays_out_as_its_program_closes() {
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(paused());
    let owner = watch_over(&shared);
    let marked = then(|| {
        clipboard.silent.set(true);
        clipboard.mark(Marker::HistoryAllowed, Some(0));
        clipboard.sequence.set(clipboard.sequence.get() + 6);
    });
    // Emptied and rendered again as it closes, without its marker.
    let closes = then(|| {
        clipboard.unmark();
        clipboard.sequence.set(clipboard.sequence.get() + 5);
    });
    let steps = vec![changed(), quiet(), sets(&owner, &clipboard, keeping_all()), marked, quiet(), closes, quiet()];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0));
}

#[test]
fn a_kind_not_kept_as_it_was_copied_stays_out_though_it_is_kept_as_it_is_rendered() {
    use ClipboardFormat::{Dib, DibV5, Files, Html, Png, Rtf, Text};
    let none = || WatchRules { most_item_bytes: 1000, ..WatchRules::default() };
    for (kind, with_text) in [(Png, false), (DibV5, false), (Dib, false), (Files, false), (Html, true), (Rtf, true)] {
        for closing in [false, true] {
            let clipboard = if with_text { FakeClipboard::with_text("a b") } else { FakeClipboard::default() };
            let clipboard = clipboard.offering(kind, b"kind");
            clipboard.copy_anew();
            clipboard.own(1, NOTEPAD);
            let shared = Shared::with_rules(none());
            let owner = watch_over(&shared);
            let renders = then(|| {
                let moved = if closing { 1 + clipboard.listed.get() } else { 1 };
                clipboard.sequence.set(clipboard.sequence.get() + moved);
                clipboard.silent.set(closing);
            });
            let copies = then(|| {
                clipboard.silent.set(false);
                clipboard.copy_anew();
            });
            let kept = sets(&owner, &clipboard, keeping_all());
            let watched = watch(&shared, &clipboard, vec![changed(), quiet(), kept, renders, quiet(), copies, quiet()]);
            let kinds: Vec<_> = watched.captures.iter().map(|capture| {
                capture.formats.iter().map(|read| read.format).filter(|format| *format != Text).collect::<Vec<_>>()
            }).collect();
            let (last, before) = kinds.split_last().expect("the next copy is read");
            assert_eq!(last, &[kind], "the next copy, whole");
            assert!(before.iter().all(Vec::is_empty), "{kind:?}, closing: {closing}: {kinds:?}");
        }
    }
}

#[test]
fn a_kind_taken_out_of_the_queue_does_not_come_back_with_its_text() {
    let clipboard = FakeClipboard::with_text("a b").offering(ClipboardFormat::Html, b"<b>");
    clipboard.copy_anew();
    clipboard.own(1, NOTEPAD);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let plain = WatchRules { keep_rich: false, ..keeping_all() };
    let steps = vec![
        changed(),
        quiet(),
        sets(&owner, &clipboard, plain),
        sets(&owner, &clipboard, keeping_all()),
        moves(&clipboard, 1, NOTEPAD),
        quiet(),
    ];
    let watched = watch(&shared, &clipboard, steps);
    assert!(watched.captures.iter().flat_map(|capture| &capture.formats).all(|read| read.format == ClipboardFormat::Text));
    assert_eq!(watched.captures.len(), 1);
}

#[test]
fn a_window_is_asked_a_few_times_in_one_look_and_no_more_once_the_watch_stops() {
    // Both the last copy and the rules replaced since are in doubt.
    let ask = |stops: bool| {
        let mut clipboard = copied(NOTEPAD, NOTEPAD);
        clipboard.sequence.set(1);
        clipboard.silent.set(true);
        let shared = Shared::with_rules(paused());
        let owner = watch_over(&shared);
        let stopped = Arc::clone(&shared);
        clipboard.on_ping = Some(Box::new(move |_| stopped.stopping.store(stops, Ordering::SeqCst)));
        let both = then(|| {
            clipboard.copy_anew();
            owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get());
            clipboard.copy_anew();
        });
        let watched = watch(&shared, &clipboard, vec![both, quiet()]);
        assert_eq!(counts(&watched), (0, 0));
        (clipboard.pings.get(), watched.limits.len())
    };
    assert_eq!(ask(false), (MOST_PINGS, 3));
    assert_eq!(ask(true), (1, 2), "nothing is waited for after the stop");
}
