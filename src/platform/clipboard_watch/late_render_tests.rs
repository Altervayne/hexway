//! Copies that change the clipboard again after they were looked at, programs
//! gone before they can be asked, and rules changed in the middle of a look.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::fake_clipboard::{Call, FakeClipboard};
use super::last_copy::{Change, LastCopy, Seen};
use super::loop_script::{HELD, NOTEPAD, Step, VAULT, changed, excluding, keeping_all, quiet, watch, watch_one};
use super::owner::Origin;
use super::rules::ReadSet;
use super::source::{ClipboardFormat, Marker};
use super::watch_loop::Woken;
use super::{ClipboardWatch, Shared, WatchRules};

/// A copy of one text by window 1 of `owner`, `front` in front: the
/// clipboard emptied, then one format.
pub(super) fn copied(owner: &str, front: &str) -> FakeClipboard {
    let clipboard = FakeClipboard::with_text("secret");
    clipboard.copy_anew();
    clipboard.own(1, owner);
    *clipboard.front.borrow_mut() = Some(front.to_owned());
    clipboard
}

/// `during` happens, then Windows says the clipboard changed.
pub(super) fn then<'a>(during: impl Fn() + 'a) -> Step<'a> {
    (Woken::Changed, Box::new(during))
}

/// The clipboard's number moves by `by` while `front` is in front.
pub(super) fn moves<'a>(clipboard: &'a FakeClipboard, by: u32, front: &'a str) -> Step<'a> {
    then(move || {
        clipboard.sequence.set(clipboard.sequence.get() + by);
        *clipboard.front.borrow_mut() = Some(front.to_owned());
    })
}

/// The owner is gone, with nothing left to render.
pub(super) fn leaves(clipboard: &FakeClipboard) {
    *clipboard.owner.borrow_mut() = None;
    clipboard.gone.set(true);
}

/// The owner renders what it promised and is gone.
pub(super) fn closes(clipboard: &FakeClipboard) -> Step<'_> {
    then(|| {
        clipboard.sequence.set(clipboard.sequence.get() + 1);
        *clipboard.owner.borrow_mut() = None;
        clipboard.gone.set(true);
        *clipboard.front.borrow_mut() = Some(NOTEPAD.to_owned());
    })
}

/// A watch that has no thread of its own, for its orders and rules.
pub(super) fn watch_over(shared: &Arc<Shared>) -> ClipboardWatch {
    ClipboardWatch { shared: Arc::clone(shared), thread: None }
}

#[test]
fn a_copy_left_out_stays_so_as_it_is_pasted_and_as_its_program_closes() {
    for clipboard in [copied(VAULT, VAULT), copied(r"C:\a\helper.exe", VAULT)] {
        let steps = vec![changed(), quiet(), moves(&clipboard, 1, NOTEPAD), quiet(), closes(&clipboard), quiet()];
        assert!(watch(&Shared::with_rules(excluding()), &clipboard, steps).captures.is_empty());
        assert_eq!(clipboard.calls(), []);
    }
}

#[test]
fn a_copy_made_during_a_pause_stays_out_after_it() {
    for closing in [false, true] {
        let clipboard = copied(NOTEPAD, NOTEPAD);
        let shared = Shared::with_rules(WatchRules { paused: true, ..keeping_all() });
        let owner = watch_over(&shared);
        let resumed: Step = (Woken::TimedOut, Box::new(|| owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get())));
        let steps = vec![changed(), quiet(), resumed, if closing { closes(&clipboard) } else { moves(&clipboard, 1, NOTEPAD) }, quiet()];
        assert!(watch(&shared, &clipboard, steps).captures.is_empty());
        assert_eq!(clipboard.calls(), []);
    }
}

#[test]
fn a_new_copy_after_one_left_out_is_read() {
    // The same window again, with the same formats: a whole copy moves the
    // number as far as the first did.
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(WatchRules { paused: true, ..keeping_all() });
    let owner = watch_over(&shared);
    let resumed: Step = (Woken::TimedOut, Box::new(|| owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get())));
    let steps = vec![changed(), quiet(), resumed, moves(&clipboard, 5, NOTEPAD), quiet()];
    assert_eq!(watch(&shared, &clipboard, steps).captures.len(), 1);

    // Another window.
    let clipboard = copied(VAULT, VAULT);
    let other = then(|| {
        clipboard.copy_anew();
        clipboard.own(2, NOTEPAD);
        *clipboard.front.borrow_mut() = Some(NOTEPAD.to_owned());
    });
    let steps = vec![changed(), quiet(), other, quiet()];
    assert_eq!(watch(&Shared::with_rules(excluding()), &clipboard, steps).captures.len(), 1);

    // A tool without a window, once the program left out has closed.
    let clipboard = copied(VAULT, VAULT);
    let steps = vec![changed(), quiet(), closes(&clipboard), quiet(), moves(&clipboard, 5, NOTEPAD), quiet()];
    let watched = watch(&Shared::with_rules(excluding()), &clipboard, steps);
    assert_eq!(watched.captures.len(), 1);
    assert_eq!(watched.captures[0].source, None);
}

#[test]
fn a_copy_seen_half_written_stays_out_and_the_next_ones_are_read() {
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(WatchRules { paused: true, ..keeping_all() });
    let owner = watch_over(&shared);
    let resumed: Step = (Woken::TimedOut, Box::new(|| owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get())));
    let rest = moves(&clipboard, 1, NOTEPAD);
    let next = || moves(&clipboard, 5, NOTEPAD);
    let steps = vec![changed(), quiet(), resumed, rest, quiet(), next(), quiet(), next(), quiet()];
    assert_eq!(watch(&shared, &clipboard, steps).captures.len(), 2, "both new copies, and not the rest of the first");
}

#[test]
fn what_the_clipboard_held_at_the_start_stays_out_as_its_program_closes() {
    let clipboard = FakeClipboard::with_text("held before");
    clipboard.sequence.set(1);
    clipboard.own(1, NOTEPAD);
    assert!(watch(&Shared::with_rules(keeping_all()), &clipboard, vec![closes(&clipboard), quiet()]).captures.is_empty());
    assert_eq!(clipboard.calls(), []);

    let clipboard = FakeClipboard::with_text("held before");
    clipboard.sequence.set(1);
    clipboard.own(1, NOTEPAD);
    let watched = watch(&Shared::with_rules(keeping_all()), &clipboard, vec![moves(&clipboard, 5, NOTEPAD), quiet()]);
    assert_eq!(watched.captures.len(), 1, "the same window's next copy");
}

#[test]
fn a_tool_without_a_window_is_read_while_the_program_left_out_stays_open() {
    let clipboard = copied(VAULT, VAULT);
    let tool = then(|| {
        clipboard.copy_anew();
        *clipboard.owner.borrow_mut() = None;
        *clipboard.front.borrow_mut() = Some(NOTEPAD.to_owned());
    });
    let watched = watch(&Shared::with_rules(excluding()), &clipboard, vec![changed(), quiet(), tool, quiet()]);
    assert_eq!(watched.captures.len(), 1);
}

/// What Windows did with its sequence number, as measured: the formats listed
/// after a change, and how far the change moved it.
#[test]
fn a_change_is_the_same_copy_when_it_moves_the_number_no_further_than_rendering_can() {
    let clipboard = FakeClipboard::default();
    clipboard.own(1, NOTEPAD);
    let mut origin = Origin::default();
    origin.note(&clipboard);
    let last = LastCopy::new(Seen { origin: origin.clone(), kinds: ReadSet::TEXT_ONLY }, true);
    let change = |listed, moved| last.change(&origin, (moved, listed), &|_| !clipboard.gone.get());
    // Text, an image, HTML or files alone, text and HTML, text and an image,
    // text and three private formats, 5, 8 and 20 formats, 20 with a text and
    // an image, then OLE copies of 1, 3 and 8.
    let copies = [(4, 5), (3, 4), (1, 2), (5, 6), (7, 8), (7, 8), (5, 6), (8, 9), (20, 21), (25, 26), (6, 7), (10, 11), (15, 16)];
    // The same rendered, and the OLE copies flushed.
    let renders = [(4, 1), (3, 1), (1, 1), (5, 2), (7, 2), (7, 4), (5, 5), (8, 8), (20, 20), (25, 20), (6, 2), (10, 2), (15, 2)];
    for (listed, moved) in copies {
        assert_eq!(change(listed, moved), Change::New, "a new copy listing {listed}");
    }
    for (listed, moved) in renders {
        assert_eq!(change(listed, moved), Change::Rendered, "{moved} rendered of {listed} listed");
    }
    // As its window closes: everything rendered, the clipboard emptied first,
    // and one format rendered while Windows takes the others off.
    leaves(&clipboard);
    for (listed, moved) in [(20, 20), (20, 21), (1, 2), (0, 1)] {
        assert_ne!(change(listed, moved), Change::New, "closing, {moved} for {listed} listed");
    }
}

#[test]
fn a_program_gone_within_the_quiet_wait_is_judged_by_what_was_seen() {
    let clipboard = copied(VAULT, NOTEPAD);
    let gone: Step = (Woken::TimedOut, Box::new(|| leaves(&clipboard)));
    assert!(watch(&Shared::with_rules(excluding()), &clipboard, vec![changed(), gone]).captures.is_empty());
    assert_eq!(clipboard.calls(), []);

    // Another window than the one that held the clipboard at the start, which
    // is gone too.
    let clipboard = copied(VAULT, NOTEPAD);
    let other = then(|| {
        clipboard.copy_anew();
        clipboard.own(2, NOTEPAD);
    });
    let gone: Step = (Woken::TimedOut, Box::new(|| leaves(&clipboard)));
    let watched = watch(&Shared::with_rules(excluding()), &clipboard, vec![other, gone]);
    assert_eq!(watched.captures[0].source.as_deref(), Some("notepad.exe"));
}

#[test]
fn a_pause_during_the_tries_or_a_read_leaves_the_copy_out() {
    let paused = || WatchRules { paused: true, ..keeping_all() };
    let clipboard = copied(NOTEPAD, NOTEPAD);
    *clipboard.refusals.borrow_mut() = vec![HELD];
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let pause: Step = (Woken::TimedOut, Box::new(|| owner.set_rules_at(paused(), &|| clipboard.sequence.get())));
    let watched = watch(&shared, &clipboard, vec![changed(), quiet(), pause]);
    assert_eq!(clipboard.calls(), [Call::Open, Call::Open, Call::Close], "nothing is read");
    assert_eq!((watched.captures.len(), watched.dropped, watched.wakes), (0, 0, 0));

    // During the last read there is no format left to ask before.
    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    clipboard.on_read = Some(Box::new(move |clipboard| owner.set_rules_at(paused(), &|| clipboard.sequence.get())));
    let watched = watch(&shared, &clipboard, vec![changed(), quiet()]);
    assert_eq!((watched.captures.len(), watched.dropped, watched.wakes), (0, 0, 0));
}

#[test]
fn a_capture_cleared_by_a_pause_does_not_come_back_as_its_program_closes() {
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let pause_and_resume: Step = (
        Woken::TimedOut,
        Box::new(|| {
            owner.set_rules_at(WatchRules { paused: true, ..keeping_all() }, &|| clipboard.sequence.get());
            owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get());
        }),
    );
    let steps = vec![changed(), quiet(), pause_and_resume, closes(&clipboard), quiet()];
    assert!(watch(&shared, &clipboard, steps).captures.is_empty());
}

#[test]
fn an_app_excluded_after_its_copy_was_read_is_not_read_again_as_it_closes() {
    let clipboard = copied(VAULT, VAULT);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let taken = std::cell::Cell::new(0);
    let exclude: Step = (
        Woken::TimedOut,
        Box::new(|| {
            taken.set(owner.take_captures().captures.len());
            owner.set_rules_at(excluding(), &|| clipboard.sequence.get());
        }),
    );
    let steps = vec![changed(), quiet(), exclude, closes(&clipboard), quiet()];
    assert!(watch(&shared, &clipboard, steps).captures.is_empty());
    assert_eq!(taken.get(), 1);
}

#[test]
fn nothing_is_asked_of_a_hung_program_and_its_copy_counts_as_lost() {
    let clipboard = copied(NOTEPAD, NOTEPAD);
    clipboard.hung.set(true);
    let watched = watch(&Shared::with_rules(keeping_all()), &clipboard, vec![changed(), quiet()]);
    assert_eq!(clipboard.calls(), [], "not even an open");
    assert_eq!((watched.captures.len(), watched.dropped, watched.wakes), (0, 1, 1));

    let marked = copied(NOTEPAD, NOTEPAD).marked(Marker::HistoryAllowed, Some(1));
    marked.hung.set(true);
    let watched = watch(&Shared::with_rules(keeping_all()), &marked, vec![changed(), quiet()]);
    assert_eq!((watched.dropped, watched.wakes), (0, 0), "a marker nobody could read is a no, and leaves no trace");
}

#[test]
fn a_copy_in_a_remote_session_is_read_as_text_alone() {
    for (remote, read) in [(true, 1), (false, 2)] {
        let clipboard = FakeClipboard::with_text("a b").offering(ClipboardFormat::Html, b"<b>");
        clipboard.remote.set(remote);
        assert_eq!(watch_one(keeping_all(), &clipboard).captures[0].formats.len(), read);
    }
}

#[test]
fn a_copy_read_again_as_its_program_closed_still_belongs_to_that_program() {
    let clipboard = copied(VAULT, VAULT);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    let exclude: Step = (Woken::TimedOut, Box::new(|| owner.set_rules_at(excluding(), &|| clipboard.sequence.get())));
    let taken: Step = (Woken::TimedOut, Box::new(|| drop(owner.take_captures())));
    let steps = vec![changed(), quiet(), taken, closes(&clipboard), quiet(), exclude];
    assert!(watch(&shared, &clipboard, steps).captures.is_empty(), "the new rules find it in the queue");
}
