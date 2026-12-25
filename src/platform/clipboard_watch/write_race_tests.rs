//! Items put back while something is copied, over the fake clipboard: a copy
//! made after the pick stays, and every copy made reaches the history.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use super::fake_clipboard::{Call, FakeClipboard};
use super::loop_script::{HELD, Step, asked, changed, failed, keeping_all, ordering, quiet, text_order, texts, watch, written};
use super::watch_loop::Woken;
use super::{Shared, WatchRules, WriteFailure, WriteOrder};

#[test]
fn a_copy_made_before_the_pick_is_kept_before_the_item_takes_its_place() {
    for renders in [false, true] {
        let mut clipboard = FakeClipboard::with_text("b");
        clipboard.copy_anew();
        if renders {
            // Its program renders it as the watch reads: the same copy.
            clipboard.on_read = Some(Box::new(|clipboard| clipboard.sequence.set(clipboard.sequence.get() + 1)));
        }
        let order = WriteOrder { since: clipboard.sequence.get(), ..text_order(1) };
        let watched = watch(&ordering(order), &clipboard, vec![asked(), quiet(), changed(), quiet()]);
        assert_eq!((texts(&watched), written(&watched)), (vec![&b"b\0"[..]], vec![1]), "renders: {renders}");
        let calls = clipboard.calls();
        let at = |wanted: fn(&Call) -> bool| calls.iter().position(wanted).unwrap();
        assert!(at(|call| matches!(call, Call::Read(..))) < at(|call| *call == Call::Empty));
    }
}

#[test]
fn a_copy_made_after_the_pick_stays_and_is_kept_unless_recording_is_paused() {
    for paused in [false, true] {
        let kept = if paused { vec![] } else { vec![&b"b\0"[..]] };
        let ordering = || {
            let shared = ordering(text_order(1));
            *shared.rules.write().unwrap() = Arc::new(WatchRules { paused, ..keeping_all() });
            shared
        };
        let clipboard = FakeClipboard::with_text("b");
        clipboard.copy_anew();
        let watched = watch(&ordering(), &clipboard, vec![asked(), quiet()]);
        assert_eq!((texts(&watched), &watched.written[..]), (kept.clone(), &failed(1, WriteFailure::Overtaken)[..]));
        assert!(!clipboard.calls().contains(&Call::Empty), "paused: {paused}");

        // It comes just before the clipboard opens for the item.
        let mut clipboard = FakeClipboard::with_text("b");
        clipboard.sequence.set(1);
        clipboard.on_open = Some(Box::new(|clipboard| {
            if clipboard.sequence.get() == 1 {
                clipboard.copy_anew();
            }
        }));
        let watched = watch(&ordering(), &clipboard, vec![asked(), quiet()]);
        assert_eq!((texts(&watched), &watched.written[..]), (kept, &failed(1, WriteFailure::Overtaken)[..]));
        assert!(!clipboard.calls().contains(&Call::Empty), "paused: {paused}");
    }
}

#[test]
fn a_copy_made_between_the_tries_of_a_write_that_fails_is_kept() {
    let clipboard = FakeClipboard::with_text("b");
    clipboard.sequence.set(1);
    *clipboard.refusals.borrow_mut() = vec![HELD; 6];
    // The pause takes the message of the change, and nothing says it again.
    let copies: Step<'_> = (Woken::Changed, Box::new(|| clipboard.copy_anew()));
    let steps = vec![asked(), quiet(), quiet(), copies, quiet(), quiet(), quiet()];
    let watched = watch(&ordering(text_order(1)), &clipboard, steps);
    assert_eq!((texts(&watched), &watched.written[..]), (vec![&b"b\0"[..]], &failed(1, WriteFailure::Busy)[..]));
}

#[test]
fn an_item_picked_while_another_is_written_takes_its_place_but_not_a_copy_s() {
    for copied in [false, true] {
        let clipboard = FakeClipboard::with_text("b");
        clipboard.sequence.set(1);
        let shared = ordering(text_order(1));
        // Picked before the first was written, and ordered after.
        let next = || {
            if copied {
                clipboard.copy_anew();
            }
            *shared.write.lock().unwrap() = Some(text_order(2));
        };
        let watched = watch(&shared, &clipboard, vec![asked(), (Woken::Asked, Box::new(next)), quiet()]);
        assert_eq!(written(&watched), if copied { vec![1] } else { vec![1, 2] });
        assert_eq!(watched.captures.len(), usize::from(copied));
    }
}

#[test]
fn a_copy_made_after_the_item_is_captured() {
    let clipboard = FakeClipboard::with_text("b");
    clipboard.sequence.set(1);
    let copies = || clipboard.copy_anew();
    let steps = vec![asked(), (Woken::Changed, Box::new(copies)), quiet()];
    let watched = watch(&ordering(text_order(1)), &clipboard, steps);
    assert_eq!((texts(&watched), written(&watched)), (vec![&b"b\0"[..]], vec![1]));
}

#[test]
fn a_copy_rendered_since_the_pick_is_no_newer_copy() {
    // Before the watch hears of it, and just before the clipboard opens.
    for (paused, opening) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut clipboard = FakeClipboard::with_text("b");
        clipboard.copy_anew();
        let picked_at = clipboard.sequence.get();
        let renders = move |clipboard: &FakeClipboard| clipboard.sequence.set(picked_at + 1);
        if opening {
            // The watch opens it first to read, unless recording is paused.
            let first = AtomicBool::new(!paused);
            clipboard.on_open = Some(Box::new(move |clipboard| {
                if !first.swap(false, Ordering::SeqCst) && clipboard.sequence.get() == picked_at {
                    renders(clipboard);
                }
            }));
        }
        let shared = Shared::with_rules(WatchRules { paused, ..keeping_all() });
        let picks: Step<'_> = (
            Woken::Asked,
            Box::new(|| {
                *shared.write.lock().unwrap() = Some(WriteOrder { since: picked_at, ..text_order(1) });
                if !opening {
                    renders(&clipboard);
                }
            }),
        );
        let watched = watch(&shared, &clipboard, vec![changed(), quiet(), picks, quiet(), quiet(), quiet()]);
        assert_eq!(written(&watched), [1], "paused: {paused}, opening: {opening}");
    }
}

#[test]
fn a_change_that_may_be_a_new_copy_is_never_written_over() {
    let clipboard = FakeClipboard::with_text("b");
    clipboard.copy_anew();
    clipboard.own(1, "app.exe");
    let shared = Shared::with_rules(WatchRules { paused: true, ..keeping_all() });
    let since = clipboard.sequence.get();
    let picks: Step<'_> = (
        Woken::Asked,
        Box::new(|| {
            *shared.write.lock().unwrap() = Some(WriteOrder { since, ..text_order(1) });
            clipboard.silent.set(true);
            clipboard.copy_anew();
        }),
    );
    let watched = watch(&shared, &clipboard, vec![changed(), quiet(), picks, quiet()]);
    assert_eq!(watched.written, failed(1, WriteFailure::Overtaken));
    assert!(!clipboard.calls().contains(&Call::Empty));
}
