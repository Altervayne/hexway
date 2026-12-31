//! Closing the ring: its keys go back to the app at once, clicks pass through
//! its window, and it fades out before the window and its surface go. A mouse
//! button still down on it holds the clicks, and the window, until it is up:
//! its release is not the app's.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::state::AppState;
use crate::platform::{MouseEvent, WindowHandle};

/// The longest a closed ring waits for a mouse button to come up.
const BUTTON_WAIT: Duration = Duration::from_secs(1);

/// When a closed ring's window goes: once its fade has run, or, with a button
/// down on it, after the wait for that button.
pub(in crate::app::state) fn gone_at(now: Instant, fade: Duration, button_down: bool) -> Instant {
    now + if button_down { BUTTON_WAIT.max(fade) } else { fade }
}

impl AppState {
    /// Close the open ring, if there is one, whatever ended it.
    pub(in crate::app::state) fn close_ring(&mut self) {
        self.ring.let_keys_go();
        if let Some(ring) = self.ring.open.take() {
            self.let_ring_go(ring);
        }
        self.follow_side_gate();
    }

    /// A pointer event reached `window`: whether it is a closed ring's, still
    /// there for a button. Once the last one is up, clicks pass through it.
    pub(in crate::app::state) fn on_leaving_ring_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let Some(serial) = self.exits.rings.find(|ring| ring.handle == window) else {
            return false;
        };
        if self.exits.rings.get_mut(serial).is_some_and(|ring| ring.steering.buttons_changed(event)) {
            self.book_ring_exit(serial);
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::gone_at;
    use std::time::{Duration, Instant};

    #[test]
    fn a_closed_ring_waits_a_second_for_a_button_and_only_its_fade_without_one() {
        let (now, fade) = (Instant::now(), Duration::from_millis(83));
        assert_eq!(gone_at(now, fade, false), now + fade);
        assert_eq!(gone_at(now, fade, true), now + Duration::from_secs(1));
        assert_eq!(gone_at(now, Duration::ZERO, false), now, "the fade has run by the time the button is up");
    }
}
