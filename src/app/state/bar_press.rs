//! A press on a bar, in its order: what it asks to open is read with the front
//! as it was, what it closes closes, and only then its menu opens.

// -- Crate Imports --
use super::AppState;
use super::start_close::StartClose;
use super::status::StatusKind;
use crate::platform::{MouseButton, MouseEvent, WindowHandle};
use crate::ui::InputOutcome;

/// Take a press on a bar in its order: what it asks to open is read first,
/// with the front as it was, then what it closes closes, and only then the
/// menu opens. `close` says whether the press ended there.
pub(super) fn in_press_order<S, P>(
    state: &mut S,
    read: impl FnOnce(&S) -> Option<P>,
    close: impl FnOnce(&mut S) -> bool,
    open: impl FnOnce(&mut S, P),
) -> bool {
    let press = read(state);
    if close(state) {
        return true;
    }
    if let Some(press) = press {
        open(state, press);
    }
    false
}

impl AppState {
    /// What a press on a bar closes, and what it and its release do for the
    /// status window and the window buttons. Returns whether the event ended
    /// there.
    pub(super) fn close_for_press(&mut self, window: WindowHandle, event: MouseEvent, outcome: &InputOutcome) -> bool {
        if outcome.pressed {
            self.close_shelf_card(true);
            let kind = outcome.pressed_opens.and_then(StatusKind::of_action);
            self.status_press(window, kind);
        }
        if let MouseEvent::Released { button: MouseButton::Left, .. } = event {
            let clicked = StatusKind::of_action(outcome.action);
            if self.status_release(window, clicked, outcome.anchor) {
                return true;
            }
        }
        if let Some(hit) = outcome.window_press {
            self.sample_window_press(window, hit);
        } else if outcome.pressed && self.flyout.visible {
            self.close_flyout(true);
        }
        if outcome.pressed && !outcome.pressed_start_toggle {
            self.close_start(StartClose::GiveBack);
        }
        false
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::in_press_order;

    #[test]
    fn a_press_reads_what_is_in_front_then_closes_then_opens() {
        let run = |menu: bool, ends: bool| {
            let steps = std::cell::RefCell::new(Vec::new());
            let ended = in_press_order(
                &mut (),
                |()| {
                    steps.borrow_mut().push("read");
                    menu.then_some(7)
                },
                |()| {
                    steps.borrow_mut().push("close");
                    ends
                },
                |(), press| {
                    assert_eq!(press, 7);
                    steps.borrow_mut().push("open");
                },
            );
            assert_eq!(ended, ends);
            steps.into_inner()
        };
        assert_eq!(run(true, false), ["read", "close", "open"]);
        assert_eq!(run(false, false), ["read", "close"]);
        assert_eq!(run(true, true), ["read", "close"], "the press ended with what it closed");
    }
}
