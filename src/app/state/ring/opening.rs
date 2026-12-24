//! The order a ring opens in, over a desk the tests fake: the keys are hooked
//! first, so a shortcut let go meanwhile is heard; the window shows once its
//! first frame is drawn; the pointer moves only once the window stands under
//! it.

// -- Crate Imports --
use crate::platform::PhysicalPoint;

/// What opening a ring does to the app and the desktop.
pub(super) trait OpeningDesk {
    /// Hear the ring's keys. Returns whether they can be.
    fn hook_keys(&mut self) -> bool;
    /// Make the hidden window and its ring. Returns how far the pointer is to
    /// move, or `None` when it could not be made.
    fn make_ring(&mut self) -> Option<PhysicalPoint>;
    /// Draw the first frame. Returns whether the ring still stands.
    fn draw_ring(&mut self) -> bool;
    fn show_ring(&mut self);
    fn jump_pointer(&mut self, shift: PhysicalPoint);
    /// No key will be heard: the ring stands open for the mouse.
    fn stand_open(&mut self);
    /// Give the keys back.
    fn let_keys_go(&mut self);
}

/// Open a ring, its keys heard when the app in front `lets_keys` be.
pub(super) fn open_in_order(desk: &mut impl OpeningDesk, lets_keys: bool) {
    let heard = lets_keys && desk.hook_keys();
    let Some(shift) = desk.make_ring() else {
        return desk.let_keys_go();
    };
    if !desk.draw_ring() {
        return desk.let_keys_go();
    }
    desk.show_ring();
    if shift != (PhysicalPoint { x: 0, y: 0 }) {
        desk.jump_pointer(shift);
    }
    if !heard {
        desk.stand_open();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpeningDesk, open_in_order};
    use crate::platform::PhysicalPoint;

    struct Desk {
        steps: Vec<&'static str>,
        hooks: bool,
        shift: Option<PhysicalPoint>,
        draws: bool,
    }

    impl Default for Desk {
        fn default() -> Desk {
            Desk { steps: Vec::new(), hooks: true, shift: Some(PhysicalPoint { x: 4, y: 0 }), draws: true }
        }
    }

    impl OpeningDesk for Desk {
        fn hook_keys(&mut self) -> bool {
            self.steps.push("hook");
            self.hooks
        }

        fn make_ring(&mut self) -> Option<PhysicalPoint> {
            self.steps.push("make");
            self.shift
        }

        fn draw_ring(&mut self) -> bool {
            self.steps.push("draw");
            self.draws
        }

        fn show_ring(&mut self) {
            self.steps.push("show");
        }

        fn jump_pointer(&mut self, shift: PhysicalPoint) {
            assert_eq!(Some(shift), self.shift);
            self.steps.push("jump");
        }

        fn stand_open(&mut self) {
            self.steps.push("stand open");
        }

        fn let_keys_go(&mut self) {
            self.steps.push("let keys go");
        }
    }

    fn steps(mut desk: Desk, lets_keys: bool) -> Vec<&'static str> {
        open_in_order(&mut desk, lets_keys);
        desk.steps
    }

    #[test]
    fn the_keys_are_hooked_then_the_window_drawn_and_shown_then_the_pointer_moved() {
        assert_eq!(steps(Desk::default(), true), ["hook", "make", "draw", "show", "jump"]);
        let still = Desk { shift: Some(PhysicalPoint { x: 0, y: 0 }), ..Desk::default() };
        assert_eq!(steps(still, true), ["hook", "make", "draw", "show"], "nothing to move");
    }

    #[test]
    fn with_no_key_to_hear_the_ring_stands_open() {
        assert_eq!(steps(Desk::default(), false), ["make", "draw", "show", "jump", "stand open"], "an administrator's app");
        let refused = Desk { hooks: false, ..Desk::default() };
        assert_eq!(steps(refused, true), ["hook", "make", "draw", "show", "jump", "stand open"]);
    }

    #[test]
    fn a_ring_that_cannot_be_made_or_drawn_gives_the_keys_back_and_never_shows() {
        assert_eq!(steps(Desk { shift: None, ..Desk::default() }, true), ["hook", "make", "let keys go"]);
        assert_eq!(steps(Desk { draws: false, ..Desk::default() }, true), ["hook", "make", "draw", "let keys go"]);
    }
}
