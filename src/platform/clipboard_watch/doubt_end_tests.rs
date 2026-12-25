//! How long a doubt lasts: it costs the one change nobody could tell from a
//! closing, and the copies after it are judged by themselves.

// -- Std Imports --
use std::cell::Cell;

// -- Crate Imports --
use super::fake_clipboard::FakeClipboard;
use super::late_render_tests::{copied, moves, then, watch_over};
use super::loop_script::{HELD, NOTEPAD, Step, VAULT, changed, excluding, keeping_all, quiet, watch};
use super::race_tests::{counts, paused, sets};
use super::source::{ClipboardFormat, Marker};
use super::watch_loop::Woken;
use super::{Shared, WatchRules};

const HELPER: &str = r"C:\a\helper.exe";

#[test]
fn a_silent_window_costs_one_copy_after_one_left_out_for_the_app_in_front() {
    // The first copy is left out at once, or was read and taken before the app
    // was excluded. Its program says of each copy that a history may keep it,
    // or says nothing.
    for (excluded_later, marked) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut clipboard = copied(HELPER, VAULT);
        if marked {
            clipboard = clipboard.marked(Marker::HistoryAllowed, Some(1));
        }
        clipboard.silent.set(true);
        let shared = Shared::with_rules(if excluded_later { keeping_all() } else { excluding() });
        let owner = watch_over(&shared);
        let taken = Cell::new(0);
        let excluded: Step = (Woken::TimedOut, Box::new(|| {
            taken.set(owner.take_captures().captures.len());
            owner.set_rules_at(excluding(), &|| clipboard.sequence.get());
        }));
        let mut steps = vec![changed(), quiet(), excluded];
        for _ in 0..3 {
            steps.extend([moves(&clipboard, 5, NOTEPAD), quiet()]);
        }
        // What the clipboard held at the start is the first doubt here.
        clipboard.answering.set(Some(1));
        let silent = then(|| clipboard.answering.set(None));
        steps.insert(2, silent);
        steps.insert(3, quiet());
        assert_eq!(counts(&watch(&shared, &clipboard, steps)), (2, 0), "later: {excluded_later}, marked: {marked}");
        assert_eq!(taken.get(), usize::from(excluded_later));
    }
}

#[test]
fn an_app_in_front_of_a_copy_left_out_in_doubt_counts_as_that_one_closes() {
    let clipboard = copied(HELPER, NOTEPAD);
    let shared = Shared::with_rules(paused());
    let owner = watch_over(&shared);
    let (resumed, excluded) = (sets(&owner, &clipboard, keeping_all()), sets(&owner, &clipboard, excluding()));
    let silent: Step = (Woken::TimedOut, Box::new(|| clipboard.silent.set(true)));
    let copies = moves(&clipboard, 5, VAULT);
    let steps = vec![
        changed(),
        quiet(),
        resumed,
        silent,
        copies,
        quiet(),
        excluded,
        moves(&clipboard, 5, NOTEPAD),
        quiet(),
        moves(&clipboard, 5, NOTEPAD),
        quiet(),
    ];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (1, 0), "the last copy alone");
}

/// A text with markup, copied by one window and then taken over by another,
/// while markup is not kept.
fn plain_copy() -> FakeClipboard {
    let clipboard = FakeClipboard::with_text("a b").offering(ClipboardFormat::Html, b"<b>");
    clipboard.copy_anew();
    clipboard.own(1, HELPER);
    clipboard
}

fn plain() -> WatchRules {
    WatchRules { keep_rich: false, ..keeping_all() }
}

#[test]
fn a_kind_kept_again_is_missing_from_one_copy_of_a_silent_window() {
    let clipboard = plain_copy();
    let shared = Shared::with_rules(plain());
    let owner = watch_over(&shared);
    let silent: Step = (Woken::TimedOut, Box::new(|| clipboard.silent.set(true)));
    let mut steps = vec![changed(), quiet(), sets(&owner, &clipboard, keeping_all()), silent];
    for _ in 0..3 {
        steps.extend([moves(&clipboard, 6, NOTEPAD), quiet()]);
    }
    let watched = watch(&shared, &clipboard, steps);
    assert_eq!(watched.captures.iter().map(|capture| capture.formats.len()).collect::<Vec<_>>(), [1, 1, 2, 2]);
}

#[test]
fn a_look_that_starts_over_forgets_neither_the_kinds_nor_a_pause() {
    // The clipboard is held as the look opens it, and rendered further before
    // the next try. The copy went from one window to another as it was made.
    for paused_then in [false, true] {
        let clipboard = plain_copy();
        let shared = Shared::with_rules(plain());
        let owner = watch_over(&shared);
        let takes_over = then(|| clipboard.own(2, NOTEPAD));
        let kept = sets(&owner, &clipboard, keeping_all());
        let renders = moves(&clipboard, 1, NOTEPAD);
        let held: Step = (Woken::TimedOut, Box::new(|| *clipboard.refusals.borrow_mut() = vec![HELD]));
        let further: Step = (Woken::Changed, Box::new(|| {
            if paused_then {
                owner.set_rules_at(paused(), &|| clipboard.sequence.get());
                owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get());
            }
            clipboard.sequence.set(clipboard.sequence.get() + 1);
        }));
        let steps = vec![changed(), takes_over, quiet(), kept, held, renders, quiet(), further, quiet()];
        let watched = watch(&shared, &clipboard, steps);
        let formats: Vec<_> = watched.captures.iter().map(|capture| capture.formats.len()).collect();
        assert_eq!(formats, if paused_then { vec![] } else { vec![1, 1] }, "paused: {paused_then}");
    }
}
