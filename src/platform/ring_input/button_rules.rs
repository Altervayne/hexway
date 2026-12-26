//! What the mouse hook takes: the chosen side button's press, with its
//! release, while the ring may open. Pure, tested without Windows. A press
//! that passed has its release passed too, whatever the setting or the gate
//! did in between, and the other side button is never touched.

// -- Crate Imports --
use super::rules::{Directive, PASS};
use super::{RingInput, SideButton};
use crate::platform::input::PhysicalPoint;

/// What the mouse hook works for, packed in one word it reads per event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ButtonOrder {
    /// The button the setting gives the ring.
    pub(super) button: Option<SideButton>,
    /// The ring may take it now: no fullscreen app is in front, no shortcut
    /// is being recorded, and the ring may open.
    pub(super) open: bool,
}

impl ButtonOrder {
    pub(super) fn pack(self) -> u64 {
        let button = match self.button {
            None => 0,
            Some(SideButton::Back) => 1,
            Some(SideButton::Forward) => 2,
        };
        button | u64::from(self.open) << 2
    }

    pub(super) fn unpack(word: u64) -> ButtonOrder {
        let button = match word & 3 {
            1 => Some(SideButton::Back),
            2 => Some(SideButton::Forward),
            _ => None,
        };
        ButtonOrder { button, open: word & 4 != 0 }
    }
}

/// One press or release of a side button.
#[derive(Clone, Copy, Debug)]
pub(super) struct ButtonEvent {
    pub(super) button: SideButton,
    pub(super) down: bool,
    pub(super) ours: bool,
    pub(super) stalled: bool,
    pub(super) at: PhysicalPoint,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ButtonRules {
    /// Whether the press of each button was swallowed: Back, then Forward.
    held: [bool; 2],
}

impl ButtonRules {
    pub(super) fn on_button(&mut self, event: ButtonEvent, order: ButtonOrder) -> Directive {
        if event.ours {
            return PASS;
        }
        let held = match event.button {
            SideButton::Back => &mut self.held[0],
            SideButton::Forward => &mut self.held[1],
        };
        if event.down {
            *held = order.open && order.button == Some(event.button) && !event.stalled;
            let say = held.then_some(RingInput::ButtonDown(event.at));
            return Directive { swallow: *held, say };
        }
        let swallow = std::mem::take(held);
        Directive { swallow, say: swallow.then_some(RingInput::ButtonUp(event.at)) }
    }

    /// Whether a swallowed press still waits for its release.
    pub(super) fn holds(&self) -> bool {
        self.held.contains(&true)
    }

    /// Forget the held buttons, as `KeyRules::forget`. Returns whether one
    /// was held.
    pub(super) fn forget(&mut self) -> bool {
        std::mem::take(&mut self.held).contains(&true)
    }

    /// Windows had removed the hook, now put back. A swallowed press never
    /// shows in Windows' own state, so a button it shows `down` went down
    /// unheard and comes up by itself. Any other may still be held: it stays
    /// taken, and its next press starts afresh. Returns whether a taken press
    /// may have ended unheard.
    pub(super) fn hook_put_back(&mut self, down: impl Fn(SideButton) -> bool) -> bool {
        let held = self.holds();
        self.held[0] &= !down(SideButton::Back);
        self.held[1] &= !down(SideButton::Forward);
        held
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ButtonEvent, ButtonOrder, ButtonRules};
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::RingInput;
    use crate::platform::ring_input::SideButton::{self, Back, Forward};

    const PLACE: PhysicalPoint = PhysicalPoint { x: -40, y: 900 };
    const BACK: ButtonOrder = ButtonOrder { button: Some(Back), open: true };

    fn event(button: SideButton, down: bool) -> ButtonEvent {
        ButtonEvent { button, down, ours: false, stalled: false, at: PLACE }
    }

    /// Whether each event was swallowed.
    fn run(rules: &mut ButtonRules, steps: &[(ButtonEvent, ButtonOrder)]) -> Vec<bool> {
        steps.iter().map(|(event, order)| rules.on_button(*event, *order).swallow).collect()
    }

    #[test]
    fn an_order_survives_its_word() {
        for button in [None, Some(Back), Some(Forward)] {
            for open in [false, true] {
                let order = ButtonOrder { button, open };
                assert_eq!(ButtonOrder::unpack(order.pack()), order);
            }
        }
        assert_eq!(ButtonOrder::unpack(0), ButtonOrder::default(), "at first nothing is taken");
    }

    #[test]
    fn the_chosen_button_is_taken_whole_and_said_with_its_place() {
        let mut rules = ButtonRules::default();
        let down = rules.on_button(event(Back, true), BACK);
        assert!(down.swallow && rules.holds());
        assert_eq!(down.say, Some(RingInput::ButtonDown(PLACE)));
        let up = rules.on_button(event(Back, false), BACK);
        assert!(up.swallow && !rules.holds());
        assert_eq!(up.say, Some(RingInput::ButtonUp(PLACE)));
    }

    #[test]
    fn the_other_button_the_gate_closed_and_no_button_chosen_all_pass() {
        let closed = ButtonOrder { open: false, ..BACK };
        let off = ButtonOrder { button: None, open: true };
        for (button, order) in [(Forward, BACK), (Back, closed), (Back, off)] {
            for down in [true, false] {
                let directive = ButtonRules::default().on_button(event(button, down), order);
                assert!(!directive.swallow && directive.say.is_none(), "{button:?} {order:?}");
            }
        }
    }

    #[test]
    fn a_change_between_press_and_release_never_splits_them() {
        let closed = ButtonOrder { open: false, ..BACK };
        let off = ButtonOrder::default();
        let forward = ButtonOrder { button: Some(Forward), open: true };
        for later in [closed, off, forward] {
            let mut rules = ButtonRules::default();
            assert_eq!(run(&mut rules, &[(event(Back, true), BACK), (event(Back, false), later)]), [true, true], "{later:?}");
            assert_eq!(run(&mut rules, &[(event(Back, true), later), (event(Back, false), BACK)]), [false, false], "{later:?}");
        }
    }

    #[test]
    fn both_buttons_held_at_once_are_told_apart() {
        let mut rules = ButtonRules::default();
        let steps = [(event(Back, true), BACK), (event(Forward, true), BACK), (event(Forward, false), BACK), (event(Back, false), BACK)];
        assert_eq!(run(&mut rules, &steps), [true, false, false, true]);
    }

    #[test]
    fn while_the_ui_is_stalled_a_press_passes_and_a_taken_one_still_ends() {
        let stalled = |down| ButtonEvent { stalled: true, ..event(Back, down) };
        let mut rules = ButtonRules::default();
        assert_eq!(run(&mut rules, &[(stalled(true), BACK), (stalled(false), BACK)]), [false, false]);
        assert_eq!(run(&mut rules, &[(event(Back, true), BACK), (stalled(false), BACK)]), [true, true]);
    }

    #[test]
    fn hexway_s_own_presses_pass_and_change_nothing() {
        let ours = |down| ButtonEvent { ours: true, ..event(Back, down) };
        let mut rules = ButtonRules::default();
        let steps = [(event(Back, true), BACK), (ours(true), BACK), (ours(false), BACK), (event(Back, false), BACK)];
        assert_eq!(run(&mut rules, &steps), [true, false, false, true]);
    }

    #[test]
    fn a_press_whose_release_was_lost_does_not_hold_the_next_one() {
        let mut rules = ButtonRules::default();
        rules.on_button(event(Back, true), BACK);
        let closed = ButtonOrder { open: false, ..BACK };
        assert_eq!(run(&mut rules, &[(event(Back, true), closed), (event(Back, false), closed)]), [false, false]);
        rules.on_button(event(Back, true), BACK);
        assert!(rules.forget() && !rules.forget());
        assert_eq!(run(&mut rules, &[(event(Back, false), BACK)]), [false]);
    }

    #[test]
    fn a_hook_put_back_keeps_a_press_still_held_and_passes_the_release_of_one_it_missed() {
        let held = || {
            let mut rules = ButtonRules::default();
            rules.on_button(event(Back, true), BACK);
            rules
        };
        let mut rules = held();
        assert!(rules.hook_put_back(|_| false), "its release may have gone by");
        assert_eq!(run(&mut rules, &[(event(Back, false), BACK)]), [true], "still held, it is seen through");
        let mut rules = held();
        rules.hook_put_back(|_| false);
        let closed = ButtonOrder { open: false, ..BACK };
        assert_eq!(run(&mut rules, &[(event(Back, true), closed), (event(Back, false), closed)]), [false, false]);
        let mut rules = held();
        assert!(rules.hook_put_back(|button| button == Back), "pressed again meanwhile");
        assert_eq!(run(&mut rules, &[(event(Back, false), BACK)]), [false], "that press went to the app");
        assert!(!ButtonRules::default().hook_put_back(|_| false), "nothing was held");
    }
}
