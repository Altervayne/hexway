//! The tail of the input that confirmed a capture, as its new editor meets
//! it. Keys held down at the hand-off (Enter, the hotkey's keys, Print
//! Screen) come up, or repeat, in the editor: until a fresh key goes down,
//! no key reaches it. A typed letter is no command key: the platform sends a
//! `Key::Typing` press ahead of one that is fresh, and a letter held from the
//! hotkey comes without it. A click by habit doubled lands on the editor as its
//! second click: a press within the double-click time and distance of the
//! pointer at the hand-off reaches nothing, nor does its release, and the
//! caption neither drags nor maximizes until that time has passed.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::KeyEvent;
use crate::screen_tools::{DoubleClick, VirtualPoint};

/// What of the confirming input may still arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arrival {
    /// When the editor took over, and where the pointer was then, in
    /// desktop pixels.
    since: Instant,
    pointer: Option<VirtualPoint>,
    /// A fresh key went down: keys reach the editor from then on.
    keys_open: bool,
    /// A press was held back: its release is too.
    holding_release: bool,
}

impl Arrival {
    pub(super) fn new(pointer: Option<VirtualPoint>, since: Instant) -> Arrival {
        Arrival { since, pointer, keys_open: false, holding_release: false }
    }

    /// Whether `event` reaches the editor.
    pub(super) fn lets_key(&mut self, event: &KeyEvent) -> bool {
        if matches!(event, KeyEvent::Pressed { repeat: false, .. }) {
            self.keys_open = true;
        }
        self.keys_open
    }

    /// Whether a press at `at`, in desktop pixels, at `now` reaches the
    /// editor: not as the second click of the confirming one.
    pub(super) fn lets_press(&mut self, at: VirtualPoint, now: Instant, rule: DoubleClick) -> bool {
        let near = self.pointer.is_some_and(|pointer| {
            (at.x - pointer.x).abs() <= rule.apart.0 / 2 && (at.y - pointer.y).abs() <= rule.apart.1 / 2
        });
        self.holding_release = near && !self.past(now, rule.within);
        !self.holding_release
    }

    /// Whether a release reaches the editor: not one of a press held back.
    pub(super) fn lets_release(&mut self) -> bool {
        !std::mem::take(&mut self.holding_release)
    }

    /// Whether the caption may drag and maximize at `now`.
    pub(super) fn caption_ready(&self, now: Instant, within: Duration) -> bool {
        self.past(now, within)
    }

    fn past(&self, now: Instant, within: Duration) -> bool {
        now.saturating_duration_since(self.since) > within
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Arrival;
    use crate::platform::{Key, KeyEvent, KeyModifiers};
    use crate::screen_tools::{DoubleClick, VirtualPoint};
    use std::time::{Duration, Instant};

    const RULE: DoubleClick = DoubleClick { within: Duration::from_millis(500), apart: (4, 4) };

    fn pressed(key: Key, repeat: bool) -> KeyEvent {
        KeyEvent::Pressed { key, modifiers: KeyModifiers::default(), repeat }
    }

    #[test]
    fn the_confirming_keys_coming_up_or_repeating_never_reach_the_editor_and_a_fresh_press_does() {
        let mut arrival = Arrival::new(None, Instant::now());
        assert!(!arrival.lets_key(&pressed(Key::Enter, true)), "Enter held from the overlay repeats");
        assert!(!arrival.lets_key(&KeyEvent::Character('a')), "a letter held from the hotkey repeats");
        assert!(!arrival.lets_key(&KeyEvent::Released { key: Key::Enter }), "Enter comes up");
        assert!(!arrival.lets_key(&pressed(Key::Enter, true)), "a repeat never opens the keys");
        assert!(!arrival.lets_key(&KeyEvent::Character('a')), "still held back");
        assert!(arrival.lets_key(&pressed(Key::Typing, false)), "a fresh letter is announced");
        assert!(arrival.lets_key(&KeyEvent::Character('a')), "and then its character reaches the editor");
        assert!(arrival.lets_key(&pressed(Key::Escape, false)), "a fresh Esc");
        assert!(arrival.lets_key(&KeyEvent::Released { key: Key::Escape }), "and everything after");
        assert!(arrival.lets_key(&pressed(Key::Enter, true)));
    }

    #[test]
    fn a_habitual_second_click_near_the_confirming_one_and_in_time_is_held_back_with_its_release() {
        let since = Instant::now();
        let point = |x, y| VirtualPoint { x, y };
        let mut arrival = Arrival::new(Some(point(100, 100)), since);
        let soon = since + Duration::from_millis(200);
        assert!(!arrival.lets_press(point(102, 98), soon, RULE), "on the Close cell or the caption: held back");
        assert!(!arrival.lets_release(), "its release too");
        assert!(arrival.lets_release(), "only that one");
        assert!(arrival.lets_press(point(103, 100), soon, RULE), "beyond the double-click distance");
        assert!(arrival.lets_release());
        let late = since + Duration::from_millis(501);
        assert!(arrival.lets_press(point(100, 100), late, RULE), "past the double-click time");
        assert!(Arrival::new(None, since).lets_press(point(100, 100), soon, RULE), "a key confirmed: no click to double");
    }

    #[test]
    fn the_caption_drags_and_maximizes_only_once_a_second_click_can_no_longer_come() {
        let since = Instant::now();
        let arrival = Arrival::new(None, since);
        assert!(!arrival.caption_ready(since, RULE.within));
        assert!(!arrival.caption_ready(since + RULE.within, RULE.within));
        assert!(arrival.caption_ready(since + RULE.within + Duration::from_millis(1), RULE.within));
    }
}
