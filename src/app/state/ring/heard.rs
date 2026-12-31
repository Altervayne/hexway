//! What the ring's two hooks heard, brought together for the ring it is for.

// -- Crate Imports --
use crate::platform::{RingHeard, RingInput, RingKey};
use crate::ring::Key;

/// What the keys hook and the side button's heard since the last look, oldest
/// first. A press of the side button ends the ring that is open or opens a
/// new one, so the keys heard after one were for a ring that is gone.
pub(super) fn in_order(keys: Vec<RingHeard>, buttons: Vec<RingHeard>) -> Vec<RingHeard> {
    let press = buttons.iter().find(|heard| matches!(heard.input, RingInput::ButtonDown(_) | RingInput::ClickDown(_))).map(|heard| heard.at);
    let mut heard: Vec<RingHeard> = keys.into_iter().filter(|key| press.is_none_or(|press| key.at <= press)).collect();
    heard.extend(buttons);
    // Stable: of one moment, the keys come first.
    heard.sort_by_key(|heard| heard.at);
    heard
}

pub(super) fn session_key(key: RingKey) -> Key {
    match key {
        RingKey::Left => Key::Left,
        RingKey::Right => Key::Right,
        RingKey::Up => Key::Up,
        RingKey::Down => Key::Down,
        RingKey::Enter => Key::Enter,
        RingKey::Escape => Key::Escape,
        RingKey::Backspace => Key::Backspace,
        RingKey::Digit(number) => Key::Digit(number),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::in_order;
    use crate::platform::{PhysicalPoint, RingHeard, RingInput, RingKey};
    use std::time::Duration;

    const PLACE: PhysicalPoint = PhysicalPoint { x: 4, y: 5 };
    const DOWN: RingInput = RingInput::ButtonDown(PLACE);
    const UP: RingInput = RingInput::ButtonUp(PLACE);
    const ESCAPE: RingInput = RingInput::Key(RingKey::Escape);

    fn heard(at: u64, input: RingInput) -> RingHeard {
        RingHeard { at: Duration::from_millis(at), input }
    }

    #[test]
    fn both_hooks_are_heard_in_the_order_of_the_hand() {
        let merged = in_order(vec![heard(20, ESCAPE)], vec![heard(30, UP)]);
        assert_eq!(merged, [heard(20, ESCAPE), heard(30, UP)]);
        let merged = in_order(vec![heard(40, ESCAPE)], vec![heard(30, UP)]);
        assert_eq!(merged, [heard(30, UP), heard(40, ESCAPE)]);
        assert!(in_order(Vec::new(), Vec::new()).is_empty());
    }

    #[test]
    fn a_key_meant_for_the_ring_before_never_reaches_the_one_a_press_opens() {
        let buttons = vec![heard(30, DOWN), heard(60, UP)];
        let keys = vec![heard(10, RingInput::OtherKey), heard(30, ESCAPE), heard(31, ESCAPE), heard(70, ESCAPE)];
        let merged = in_order(keys, buttons);
        assert_eq!(merged, [heard(10, RingInput::OtherKey), heard(30, ESCAPE), heard(30, DOWN), heard(60, UP)]);
    }
}
