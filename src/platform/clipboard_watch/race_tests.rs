//! What comes between two of the watch's own calls, or before it gets to run
//! at all: a program half closed, a copy half written, rules relaxed before
//! the copy was looked at. A copy that must be left out is neither recorded
//! nor counted, and a new one is read.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use super::fake_clipboard::{During, FakeClipboard};
use super::late_render_tests::{copied, leaves, moves, then, watch_over};
use super::look::held_at_start;
use super::loop_script::{HELD, NOTEPAD, Step, VAULT, Watched, changed, excluding, keeping_all, quiet, watch};
use super::watch_loop::Woken;
use super::{ClipboardWatch, Shared, WatchRules};

pub(super) fn paused() -> WatchRules {
    WatchRules { paused: true, ..keeping_all() }
}

/// `rules` are set; Windows says nothing of it.
pub(super) fn sets<'a>(owner: &'a ClipboardWatch, clipboard: &'a FakeClipboard, rules: WatchRules) -> Step<'a> {
    (Woken::TimedOut, Box::new(move || owner.set_rules_at(rules.clone(), &|| clipboard.sequence.get())))
}

pub(super) fn counts(watched: &Watched) -> (usize, u64) {
    (watched.captures.len(), watched.dropped)
}

/// `during` once, the first time it is called after `armed` is set.
fn once(armed: &Arc<AtomicBool>, during: impl Fn(&FakeClipboard) + Send + 'static) -> Option<During> {
    let armed = Arc::clone(armed);
    Some(Box::new(move |clipboard| {
        if armed.swap(false, Ordering::SeqCst) {
            during(clipboard);
        }
    }))
}

fn arms(armed: &AtomicBool) -> Step<'_> {
    (Woken::TimedOut, Box::new(|| armed.store(true, Ordering::SeqCst)))
}

#[test]
fn a_closing_program_is_left_out_before_its_window_is_gone() {
    // It renders one format, or empties the clipboard first. Windows has taken
    // the clipboard from it or not, and the window is there. The clipboard
    // opens, or another program holds it.
    for case in 0..8 {
        let (moved, owned, held) = (if case & 1 == 0 { 1 } else { 5 }, case & 2 == 0, case & 4 == 0);
        let clipboard = copied(NOTEPAD, NOTEPAD);
        let shared = Shared::with_rules(paused());
        let owner = watch_over(&shared);
        let closing = then(|| {
            clipboard.sequence.set(clipboard.sequence.get() + moved);
            clipboard.silent.set(true);
            if !owned {
                *clipboard.owner.borrow_mut() = None;
            }
            if held {
                *clipboard.refusals.borrow_mut() = vec![HELD; 6];
            }
        });
        let mut steps = vec![changed(), quiet(), sets(&owner, &clipboard, keeping_all()), closing];
        steps.extend((0..8).map(|_| quiet()));
        assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0), "moved: {moved}, owned: {owned}, held: {held}");
        assert_eq!(clipboard.calls(), []);
    }
}

#[test]
fn a_window_too_busy_to_answer_costs_one_copy_and_no_more() {
    for owned in [false, true] {
        let clipboard = copied(NOTEPAD, NOTEPAD);
        let shared = Shared::with_rules(paused());
        let owner = watch_over(&shared);
        let copies = || {
            then(|| {
                clipboard.silent.set(true);
                if !owned {
                    *clipboard.owner.borrow_mut() = None;
                }
                clipboard.sequence.set(clipboard.sequence.get() + 5);
            })
        };
        let resumed = sets(&owner, &clipboard, keeping_all());
        let steps = vec![changed(), quiet(), resumed, copies(), quiet(), copies(), quiet(), copies(), quiet()];
        assert_eq!(counts(&watch(&shared, &clipboard, steps)), (2, 0), "owned: {owned}");
    }

    // Copied during a pause, that one copy is left out for good.
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(paused());
    let owner = watch_over(&shared);
    let copies = || {
        then(|| {
            clipboard.silent.set(true);
            clipboard.sequence.set(clipboard.sequence.get() + 5);
        })
    };
    let resumed = sets(&owner, &clipboard, keeping_all());
    let steps = vec![changed(), quiet(), copies(), quiet(), resumed, copies(), quiet()];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (0, 0), "its closing is still to come");
}

#[test]
fn a_copy_made_under_stricter_rules_stays_out_though_it_is_looked_at_after_them() {
    for (stricter, relaxed) in [(paused(), keeping_all()), (excluding(), keeping_all())] {
        for closing in [false, true] {
            let clipboard = copied(VAULT, VAULT);
            clipboard.sequence.set(1);
            let shared = Shared::with_rules(stricter.clone());
            // The message of the copy comes after the new rules.
            let owner = watch_over(&shared);
            let relaxed = relaxed.clone();
            let copies = then(|| {
                clipboard.copy_anew();
                owner.set_rules_at(relaxed.clone(), &|| clipboard.sequence.get());
            });
            let renders = moves(&clipboard, if closing { 5 } else { 1 }, NOTEPAD);
            let closes: Step = (Woken::Changed, Box::new(|| {
                renders.1();
                if closing {
                    leaves(&clipboard);
                }
            }));
            let next = then(|| {
                clipboard.copy_anew();
                clipboard.own(2, NOTEPAD);
            });
            let steps = vec![copies, quiet(), closes, quiet(), next, quiet()];
            let watched = watch(&shared, &clipboard, steps);
            assert_eq!(counts(&watched), (1, 0), "the next copy alone, closing: {closing}");
            assert_eq!(watched.captures[0].source.as_deref(), Some("notepad.exe"));
        }
    }
}

#[test]
fn a_pause_come_and_gone_before_the_look_leaves_the_copy_out() {
    // Before the look, and in the middle of its read.
    let clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(keeping_all());
    let resumed = watch_over(&shared);
    let rules = then(|| {
        for rules in [paused(), keeping_all()] {
            resumed.set_rules_at(rules, &|| clipboard.sequence.get());
        }
    });
    assert_eq!(counts(&watch(&shared, &clipboard, vec![rules, quiet()])), (0, 0));

    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    let shared = Shared::with_rules(keeping_all());
    let owner = watch_over(&shared);
    clipboard.on_read = Some(Box::new(move |clipboard| {
        for rules in [paused(), keeping_all()] {
            owner.set_rules_at(rules, &|| clipboard.sequence.get());
        }
    }));
    assert_eq!(counts(&watch(&shared, &clipboard, vec![changed(), quiet()])), (0, 0));
}

#[test]
fn a_copy_made_after_a_pause_is_read_though_one_made_during_it_was_never_looked_at() {
    for (silent, read) in [(false, 1), (true, 0)] {
        let clipboard = copied(NOTEPAD, NOTEPAD);
        clipboard.sequence.set(1);
        let shared = Shared::with_rules(paused());
        let owner = watch_over(&shared);
        let both = then(|| {
            clipboard.copy_anew();
            owner.set_rules_at(keeping_all(), &|| clipboard.sequence.get());
            clipboard.copy_anew();
            clipboard.silent.set(silent);
        });
        assert_eq!(counts(&watch(&shared, &clipboard, vec![both, quiet()])), (read, 0), "silent: {silent}");

        // The same after a copy that was read and taken, by an app excluded for
        // a while.
        let clipboard = copied(VAULT, VAULT);
        let shared = Shared::with_rules(keeping_all());
        let owner = watch_over(&shared);
        let both = then(|| {
            assert_eq!(owner.take_captures().captures.len(), 1);
            for rules in [excluding(), keeping_all()] {
                owner.set_rules_at(rules, &|| clipboard.sequence.get());
                clipboard.copy_anew();
            }
            clipboard.silent.set(silent);
        });
        assert_eq!(counts(&watch(&shared, &clipboard, vec![changed(), quiet(), both, quiet()])), (read, 0), "silent: {silent}");
    }
}

#[test]
fn a_copy_that_comes_as_the_look_begins_is_never_judged_by_the_one_before_it() {
    // Between the last note of who owns the clipboard and its number.
    let armed = Arc::new(AtomicBool::new(false));
    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    clipboard.on_sequence = once(&armed, |clipboard| {
        clipboard.copy_anew();
        clipboard.own(2, VAULT);
    });
    let watched = watch(&Shared::with_rules(excluding()), &clipboard, vec![changed(), arms(&armed), quiet()]);
    assert_eq!(counts(&watched), (0, 0));
    assert_eq!(clipboard.calls(), []);

    // Seen as its owner is noted, and its window gone before the next look.
    let armed = Arc::new(AtomicBool::new(false));
    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    clipboard.on_owner = once(&armed, |clipboard| {
        clipboard.copy_anew();
        clipboard.own(2, VAULT);
    });
    clipboard.on_listed = Some(Box::new(|clipboard| {
        if clipboard.sequence.get() > 6 {
            *clipboard.owner.borrow_mut() = None;
        }
    }));
    let watched = watch(&Shared::with_rules(excluding()), &clipboard, vec![changed(), arms(&armed), quiet()]);
    assert_eq!(counts(&watched), (0, 0));
    assert_eq!(clipboard.calls(), []);
}

#[test]
fn a_new_copy_still_being_written_as_its_formats_are_counted_is_read() {
    let armed = Arc::new(AtomicBool::new(false));
    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    clipboard.on_listed = once(&armed, |clipboard| {
        clipboard.sequence.set(clipboard.sequence.get() + 4);
        clipboard.listed.set(5);
    });
    let shared = Shared::with_rules(paused());
    let owner = watch_over(&shared);
    let begins = moves(&clipboard, 2, NOTEPAD);
    let steps = vec![changed(), quiet(), sets(&owner, &clipboard, keeping_all()), begins, arms(&armed), quiet(), quiet()];
    assert_eq!(counts(&watch(&shared, &clipboard, steps)), (1, 0));
}

#[test]
fn the_rest_of_a_copy_nobody_owns_is_left_out_like_its_beginning() {
    let clipboard = copied(VAULT, VAULT);
    *clipboard.owner.borrow_mut() = None;
    let steps = vec![changed(), quiet(), moves(&clipboard, 2, NOTEPAD), quiet(), moves(&clipboard, 5, NOTEPAD), quiet()];
    assert_eq!(counts(&watch(&Shared::with_rules(excluding()), &clipboard, steps)), (1, 0), "the next copy alone");
}

#[test]
fn what_is_held_at_the_start_is_known_whole_though_its_program_closes_meanwhile() {
    let armed = Arc::new(AtomicBool::new(true));
    let mut clipboard = copied(NOTEPAD, NOTEPAD);
    let number = clipboard.sequence.get();
    clipboard.on_owner = once(&armed, |clipboard| {
        clipboard.sequence.set(clipboard.sequence.get() + 5);
        leaves(clipboard);
    });
    let (seen, origin) = held_at_start(&clipboard);
    assert_eq!((seen, origin.owners.len()), (number + 5, 0));
}
