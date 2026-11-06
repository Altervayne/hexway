//! What explains a taskbar window found shown, per window, on the UI
//! thread: the watch heard it show, or a look already asked it to hide and
//! the asynchronous hide has not landed yet. Both are kept until a look sees
//! the window hidden, so a hide still in flight is never taken for a show
//! nobody heard.

// -- Std Imports --
use std::cell::RefCell;

/// A window's handle bits.
type WindowBits = isize;

thread_local! {
    static SHOW_NOTES: RefCell<ShowNotes> = const { RefCell::new(ShowNotes { heard: Vec::new(), asked: Vec::new() }) };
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

/// The windows heard showing and the windows asked to hide, each until a
/// look sees it hidden.
#[derive(Debug, Default)]
struct ShowNotes {
    heard: Vec<WindowBits>,
    asked: Vec<WindowBits>,
}

impl ShowNotes {
    fn heard(&mut self, window: WindowBits) {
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
}

/// The watch heard `window` show.
pub(super) fn note_heard(window: WindowBits) {
    SHOW_NOTES.with_borrow_mut(|notes| notes.heard(window));
}

/// A look found `window` `visible` or not.
pub(super) fn note_looked(window: WindowBits, visible: bool) -> WindowLook {
    SHOW_NOTES.with_borrow_mut(|notes| notes.looked(window, visible))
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
    use super::{ShowNotes, WindowLook, unheard_show};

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
}
