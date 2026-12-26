//! What explains a taskbar window found shown, per window, on the UI
//! thread: the watch heard it show, or a look already asked it to hide and
//! the asynchronous hide has not landed yet. Both are kept until a look sees
//! the window hidden, so a hide still in flight is never taken for a show
//! nobody heard. The show event waits in the UI thread's queue while a
//! handler runs, so a look can find the window before its event is
//! delivered: an unexplained find stays pending, seen hidden or not, and
//! counts only once the event had its time to come.

// -- Std Imports --
use std::cell::RefCell;
use std::time::Duration;

/// A window's handle bits.
type WindowBits = isize;

/// How long a pending find waits for its show event, from the first tick
/// that sees it, not from the look, so a handler that runs long after the
/// look takes nothing from the wait. Between one tick and two, so
/// ticks a second apart count a find at the third and a late tick followed
/// closely by the next does not cut the wait short.
const EVENT_WAIT: Duration = Duration::from_millis(1500);

thread_local! {
    static SHOW_NOTES: RefCell<ShowNotes> = const { RefCell::new(ShowNotes { heard: Vec::new(), asked: Vec::new(), pending: Vec::new() }) };
}

/// What a look found of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WindowLook {
    Hidden,
    /// Shown, to hide; `unheard` when no show was heard for it and no hide
    /// was asked of it since it was last seen hidden.
    Shown { unheard: bool },
}

/// Whether a window found `visible` showed with nothing to explain it:
/// no show `heard`, no hide `asked` and still in flight.
fn unheard_show(heard: bool, asked: bool, visible: bool) -> bool {
    visible && !heard && !asked
}

/// A window the look `by` found shown with nothing to explain it.
#[derive(Clone, Copy, Debug)]
struct PendingFind {
    window: WindowBits,
    by: &'static str,
    /// The first tick that saw the find.
    waits_since: Option<Duration>,
}

/// The windows heard showing and the windows asked to hide, each until a
/// look sees it hidden, and the finds whose show event may still come.
#[derive(Debug, Default)]
struct ShowNotes {
    heard: Vec<WindowBits>,
    asked: Vec<WindowBits>,
    pending: Vec<PendingFind>,
}

impl ShowNotes {
    /// An event of `window` also explains every pending find of it.
    fn heard(&mut self, window: WindowBits) {
        self.pending.retain(|find| find.window != window);
        if !self.heard.contains(&window) {
            self.heard.push(window);
        }
    }

    /// A look found `window` `visible` or not; one found shown is noted as
    /// asked to hide.
    fn looked(&mut self, window: WindowBits, visible: bool) -> WindowLook {
        if !visible {
            self.heard.retain(|heard| *heard != window);
            self.asked.retain(|asked| *asked != window);
            return WindowLook::Hidden;
        }
        let asked = self.asked.contains(&window);
        let unheard = unheard_show(self.heard.contains(&window), asked, visible);
        if !asked {
            self.asked.push(window);
        }
        WindowLook::Shown { unheard }
    }

    /// The look `by` found `window` shown unheard: its event may still come.
    fn found_unheard(&mut self, window: WindowBits, by: &'static str) {
        self.pending.push(PendingFind { window, by, waits_since: None });
    }

    /// A tick at `now`: the finds whose event had its time and never came
    /// leave, each its window and its look.
    fn settle(&mut self, now: Duration) -> Vec<(WindowBits, &'static str)> {
        let mut unheard = Vec::new();
        self.pending.retain_mut(|find| {
            let waits = now.saturating_sub(*find.waits_since.get_or_insert(now)) < EVENT_WAIT;
            if !waits {
                unheard.push((find.window, find.by));
            }
            waits
        });
        unheard
    }
}

/// The watch heard `window` show.
pub(super) fn note_heard(window: WindowBits) {
    SHOW_NOTES.with_borrow_mut(|notes| notes.heard(window));
}

/// A look found `window` `visible` or not.
pub(super) fn note_looked(window: WindowBits, visible: bool) -> WindowLook {
    SHOW_NOTES.with_borrow_mut(|notes| notes.looked(window, visible))
}

/// The look `by` found `window` shown unheard.
pub(super) fn note_found_unheard(window: WindowBits, by: &'static str) {
    SHOW_NOTES.with_borrow_mut(|notes| notes.found_unheard(window, by));
}

/// The finds whose event never came, as of the tick at `now`.
pub(super) fn settle_finds(now: Duration) -> Vec<(WindowBits, &'static str)> {
    SHOW_NOTES.with_borrow_mut(|notes| notes.settle(now))
}

/// Forget the pending finds: the hold they belong to ended.
pub fn forget_unheard_finds() {
    SHOW_NOTES.with_borrow_mut(|notes| notes.pending.clear());
}

/// Forget every note: the watch they belong to ended.
pub(super) fn forget_notes() {
    SHOW_NOTES.with_borrow_mut(|notes| *notes = ShowNotes::default());
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ShowNotes, WindowLook, forget_notes, forget_unheard_finds, note_found_unheard, settle_finds, unheard_show,
    };
    use std::time::Duration;

    /// A look `by` at `window`, its unheard find kept as the hide keeps it.
    fn look(notes: &mut ShowNotes, window: isize, visible: bool, by: &'static str) {
        if notes.looked(window, visible) == (WindowLook::Shown { unheard: true }) {
            notes.found_unheard(window, by);
        }
    }

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn only_a_shown_window_with_no_show_heard_and_no_hide_in_flight_is_unheard() {
        assert!(unheard_show(false, false, true));
        assert!(!unheard_show(true, false, true), "heard");
        assert!(!unheard_show(false, true, true), "its hide is still in flight");
        assert!(!unheard_show(true, true, true));
        for (heard, asked) in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(!unheard_show(heard, asked, false), "hidden");
        }
    }

    #[test]
    fn a_heard_window_hidden_by_the_show_and_seen_again_by_the_layout_pass_is_not_unheard() {
        let mut notes = ShowNotes::default();
        notes.heard(7);
        assert_eq!(notes.looked(7, true), WindowLook::Shown { unheard: false }, "the show's hide");
        assert_eq!(notes.looked(7, true), WindowLook::Shown { unheard: false }, "the same round's sweep, the hide in flight");
        assert_eq!(notes.looked(7, false), WindowLook::Hidden);
        assert_eq!(notes.looked(7, true), WindowLook::Shown { unheard: true }, "shown again with no show heard");
    }

    #[test]
    fn an_unheard_window_is_said_once_until_it_is_seen_hidden() {
        let mut notes = ShowNotes::default();
        assert_eq!(notes.looked(9, true), WindowLook::Shown { unheard: true });
        assert_eq!(notes.looked(9, true), WindowLook::Shown { unheard: false }, "its own hide in flight");
        assert_eq!(notes.looked(9, false), WindowLook::Hidden);
        notes.heard(9);
        assert_eq!(notes.looked(9, true), WindowLook::Shown { unheard: false });
        assert_eq!(notes.looked(4, false), WindowLook::Hidden, "another window changes nothing");
        assert!(notes.heard.contains(&9) && notes.asked.contains(&9));
    }

    #[test]
    fn a_show_whose_event_comes_just_after_the_look_is_never_counted() {
        let mut notes = ShowNotes::default();
        look(&mut notes, 7, true, "layout");
        notes.heard(7);
        assert!((0..10).all(|tick| notes.settle(at(tick * 1000)).is_empty()));
        // Its hide landed and was seen before the event came.
        look(&mut notes, 7, false, "tick");
        look(&mut notes, 7, true, "layout");
        look(&mut notes, 7, false, "tick");
        assert!(notes.settle(at(10_000)).is_empty());
        notes.heard(7);
        assert!((11..20).all(|tick| notes.settle(at(tick * 1000)).is_empty()));
    }

    #[test]
    fn a_show_whose_event_never_comes_is_counted_once_at_the_third_tick() {
        let mut notes = ShowNotes::default();
        look(&mut notes, 7, true, "layout");
        look(&mut notes, 7, false, "tick");
        notes.heard(8);
        assert!(notes.settle(at(5000)).is_empty(), "the first tick starts the wait, however long ago the look was");
        assert!(notes.settle(at(6000)).is_empty());
        assert_eq!(notes.settle(at(7000)), [(7, "layout")], "another window's event explains nothing");
        assert!(notes.settle(at(8000)).is_empty(), "once");
    }

    #[test]
    fn a_late_tick_followed_closely_by_the_next_does_not_cut_the_wait_short() {
        let mut notes = ShowNotes::default();
        look(&mut notes, 7, true, "bands");
        assert!([5000, 5010, 6000, 6400].into_iter().all(|tick| notes.settle(at(tick)).is_empty()));
        assert_eq!(notes.settle(at(7000)), [(7, "bands")]);
    }

    /// A show every 2 s for 60 s, each found by a layout look before its
    /// event, which comes `event_after` ms later or never. Returns how many
    /// are counted.
    fn counted_in_quick_repeats(event_after: Option<u64>) -> usize {
        let mut notes = ShowNotes::default();
        let mut counted = 0;
        for moment in (0..66_000).step_by(100) {
            let since_show = moment % 2000;
            if moment < 60_000 && since_show == 0 {
                look(&mut notes, 7, true, "layout");
            }
            if moment < 62_000 && Some(since_show) == event_after {
                notes.heard(7);
            }
            if since_show == 500 {
                look(&mut notes, 7, false, "bands");
            }
            if moment % 1000 == 900 {
                counted += notes.settle(at(moment)).len();
            }
        }
        counted
    }

    #[test]
    fn quick_repeats_are_never_counted_with_late_events_and_all_counted_without() {
        assert_eq!(counted_in_quick_repeats(Some(100)), 0);
        assert_eq!(counted_in_quick_repeats(Some(1500)), 0, "past a tick, the window long hidden");
        assert_eq!(counted_in_quick_repeats(None), 30);
    }

    #[test]
    fn a_second_show_while_the_first_waits_is_counted_apart_and_one_event_explains_both() {
        let both = || {
            let mut notes = ShowNotes::default();
            look(&mut notes, 7, true, "layout");
            assert!(notes.settle(at(0)).is_empty());
            look(&mut notes, 7, false, "tick");
            look(&mut notes, 7, true, "bands");
            assert!(notes.settle(at(1000)).is_empty());
            notes
        };
        let mut never = both();
        assert_eq!(never.settle(at(2000)), [(7, "layout")]);
        assert_eq!(never.settle(at(3000)), [(7, "bands")]);
        let mut late = both();
        late.heard(7);
        assert!((2..9).all(|tick| late.settle(at(tick * 1000)).is_empty()));
    }

    #[test]
    fn the_watch_or_the_hold_ending_forgets_the_pending_finds() {
        for forget in [forget_notes, forget_unheard_finds] {
            note_found_unheard(7, "tick");
            assert!(settle_finds(at(0)).is_empty());
            forget();
            assert!(settle_finds(at(9000)).is_empty() && settle_finds(at(19_000)).is_empty());
        }
    }
}
