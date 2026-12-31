//! What the mouse hook takes, each press with its release, while the ring may
//! open: the chosen side button, and the chosen button clicked with exactly
//! the chosen keys held. Pure, tested without Windows. A press that passed has
//! its release passed too, whatever the keys, the setting or the gate did in
//! between, and no other button is touched.

// -- Crate Imports --
use super::rules::{Directive, PASS};
use super::{RingInput, RingPresses, SideButton};
use crate::config::{ChordButton, MouseChord};
use crate::platform::input::PhysicalPoint;
use crate::platform::masking_key::acts_alone;

/// What the mouse hook works for, packed in one word it reads per event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ButtonOrder {
    /// What the settings give the ring.
    pub(super) presses: RingPresses,
    /// The ring may take them now: no fullscreen app is in front, no shortcut
    /// is being recorded, and the ring may open.
    pub(super) open: bool,
    /// A ring is on screen: a click is its own, with keys held or not.
    pub(super) ring_up: bool,
}

impl ButtonOrder {
    pub(super) fn pack(self) -> u64 {
        let side = match self.presses.side {
            None => 0,
            Some(SideButton::Back) => 1,
            Some(SideButton::Forward) => 2,
        };
        let click = self.presses.click.map_or(0, |chord| {
            let button = match chord.button {
                ChordButton::Left => 0,
                ChordButton::Right => 1,
                ChordButton::Middle => 2,
            };
            let keys = u64::from(chord.control) | u64::from(chord.alt) << 1 | u64::from(chord.shift) << 2;
            1 | keys << 1 | button << 4
        });
        side | u64::from(self.open) << 2 | u64::from(self.ring_up) << 3 | click << 4
    }

    pub(super) fn unpack(word: u64) -> ButtonOrder {
        let side = match word & 3 {
            1 => Some(SideButton::Back),
            2 => Some(SideButton::Forward),
            _ => None,
        };
        let click = word >> 4;
        let click = (click & 1 != 0).then_some(MouseChord {
            control: click & 2 != 0,
            alt: click & 4 != 0,
            shift: click & 8 != 0,
            button: match click >> 4 {
                1 => ChordButton::Right,
                2 => ChordButton::Middle,
                _ => ChordButton::Left,
            },
        });
        ButtonOrder { presses: RingPresses { side, click }, open: word & 4 != 0, ring_up: word & 8 != 0 }
    }
}

/// A button the hook may take: a side one, or one of a click's, by the name
/// Windows' settings give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    Side(SideButton),
    Click(ChordButton),
}

impl Button {
    /// Every one, in the order the held presses are kept.
    pub(super) const ALL: [Button; 5] = [
        Button::Side(SideButton::Back),
        Button::Side(SideButton::Forward),
        Button::Click(ChordButton::Left),
        Button::Click(ChordButton::Right),
        Button::Click(ChordButton::Middle),
    ];

    fn index(self) -> usize {
        match self {
            Button::Side(SideButton::Back) => 0,
            Button::Side(SideButton::Forward) => 1,
            Button::Click(ChordButton::Left) => 2,
            Button::Click(ChordButton::Right) => 3,
            Button::Click(ChordButton::Middle) => 4,
        }
    }
}

/// The modifier keys down as a click's button goes down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Keys {
    pub(super) control: bool,
    pub(super) alt: bool,
    pub(super) shift: bool,
    pub(super) windows: bool,
}

/// One press or release of a button.
#[derive(Clone, Copy, Debug)]
pub(super) struct ButtonEvent {
    pub(super) button: Button,
    pub(super) down: bool,
    pub(super) ours: bool,
    pub(super) stalled: bool,
    /// Read for a press of the click's button only.
    pub(super) keys: Keys,
    pub(super) at: PhysicalPoint,
}

/// Whether the ring takes this press.
fn takes(event: ButtonEvent, order: ButtonOrder) -> bool {
    order.open
        && !event.stalled
        && match event.button {
            Button::Side(side) => order.presses.side == Some(side),
            Button::Click(button) => !order.ring_up
                && order.presses.click.is_some_and(|chord| {
                    let asked = Keys { control: chord.control, alt: chord.alt, shift: chord.shift, windows: false };
                    chord.button == button && event.keys == asked
                }),
        }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ButtonRules {
    /// Whether the press of each button was swallowed, as `Button::ALL`.
    held: [bool; 5],
    /// A click was taken whose keys do something of their own let go alone.
    mask_due: bool,
}

impl ButtonRules {
    pub(super) fn on_button(&mut self, event: ButtonEvent, order: ButtonOrder) -> Directive {
        if event.ours {
            return PASS;
        }
        let held = &mut self.held[event.button.index()];
        if event.down {
            *held = takes(event, order);
            let say = match event.button {
                Button::Side(_) => RingInput::ButtonDown(event.at),
                Button::Click(_) => RingInput::ClickDown(event.at),
            };
            let Keys { control, alt, shift, .. } = event.keys;
            let click = matches!(event.button, Button::Click(_));
            self.mask_due |= *held && click && acts_alone(control, alt, shift);
            return Directive { swallow: *held, say: held.then_some(say) };
        }
        let swallow = std::mem::take(held);
        Directive { swallow, say: swallow.then_some(RingInput::ButtonUp(event.at)) }
    }

    /// Whether the click's keys are to be masked now. Said once per press.
    pub(super) fn take_mask(&mut self) -> bool {
        std::mem::take(&mut self.mask_due)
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
    pub(super) fn hook_put_back(&mut self, down: impl Fn(Button) -> bool) -> bool {
        let held = self.holds();
        for button in Button::ALL {
            let taken = &mut self.held[button.index()];
            *taken = *taken && !down(button);
        }
        held
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Button, ButtonEvent, ButtonOrder, ButtonRules, Keys};
    use crate::config::{ChordButton, MouseChord};
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::SideButton::{self, Back, Forward};
    use crate::platform::ring_input::{RingInput, RingPresses};

    const PLACE: PhysicalPoint = PhysicalPoint { x: -40, y: 900 };
    const BACK: ButtonOrder = ButtonOrder { presses: RingPresses { side: Some(Back), click: None }, open: true, ring_up: false };
    const ALT_RIGHT: ButtonOrder =
        ButtonOrder { presses: RingPresses { side: None, click: Some(MouseChord::ALT_RIGHT) }, open: true, ring_up: false };
    const ALT: Keys = Keys { control: false, alt: true, shift: false, windows: false };

    fn event(button: SideButton, down: bool) -> ButtonEvent {
        ButtonEvent { button: Button::Side(button), down, ours: false, stalled: false, keys: Keys::default(), at: PLACE }
    }

    fn click(button: ChordButton, down: bool, keys: Keys) -> ButtonEvent {
        ButtonEvent { button: Button::Click(button), keys, ..event(Back, down) }
    }

    /// Whether each event was swallowed.
    fn run(rules: &mut ButtonRules, steps: &[(ButtonEvent, ButtonOrder)]) -> Vec<bool> {
        steps.iter().map(|(event, order)| rules.on_button(*event, *order).swallow).collect()
    }

    #[test]
    fn an_order_survives_its_word() {
        let chords = [ChordButton::Left, ChordButton::Right, ChordButton::Middle].into_iter().flat_map(|button| {
            (1..8).map(move |keys| Some(MouseChord { control: keys & 1 != 0, alt: keys & 2 != 0, shift: keys & 4 != 0, button }))
        });
        for click in chords.chain([None]) {
            for side in [None, Some(Back), Some(Forward)] {
                for (open, ring_up) in [(false, false), (true, false), (false, true), (true, true)] {
                    let order = ButtonOrder { presses: RingPresses { side, click }, open, ring_up };
                    assert_eq!(ButtonOrder::unpack(order.pack()), order);
                }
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
    fn a_click_with_exactly_its_keys_is_taken_as_a_pair_though_the_keys_go_first() {
        let mut rules = ButtonRules::default();
        let down = rules.on_button(click(ChordButton::Right, true, ALT), ALT_RIGHT);
        assert!(down.swallow);
        assert_eq!(down.say, Some(RingInput::ClickDown(PLACE)));
        assert!(rules.take_mask() && !rules.take_mask(), "its Alt is masked once, by the hook's thread");
        let up = rules.on_button(click(ChordButton::Right, false, Keys::default()), ALT_RIGHT);
        assert!(up.swallow && !rules.holds());
        assert_eq!(up.say, Some(RingInput::ButtonUp(PLACE)));
    }

    #[test]
    fn every_other_click_passes_with_its_release() {
        let keys = |control, alt, shift, windows| Keys { control, alt, shift, windows };
        for (button, held, order) in [
            (ChordButton::Right, Keys::default(), ALT_RIGHT),
            (ChordButton::Left, ALT, ALT_RIGHT),
            (ChordButton::Middle, ALT, ALT_RIGHT),
            (ChordButton::Right, keys(true, true, false, false), ALT_RIGHT),
            (ChordButton::Right, keys(false, true, true, false), ALT_RIGHT),
            (ChordButton::Right, keys(false, true, false, true), ALT_RIGHT),
            (ChordButton::Right, keys(true, false, false, false), ALT_RIGHT),
            (ChordButton::Right, ALT, ButtonOrder { open: false, ..ALT_RIGHT }),
            (ChordButton::Right, ALT, ButtonOrder { ring_up: true, ..ALT_RIGHT }),
            (ChordButton::Right, ALT, BACK),
        ] {
            let mut rules = ButtonRules::default();
            let steps = [(click(button, true, held), order), (click(button, false, ALT), ALT_RIGHT)];
            assert_eq!(run(&mut rules, &steps), [false, false], "{button:?} {held:?} {order:?}");
        }
    }

    #[test]
    fn a_ring_on_screen_leaves_the_side_button_the_ring_s() {
        let up = ButtonOrder { ring_up: true, ..BACK };
        assert_eq!(run(&mut ButtonRules::default(), &[(event(Back, true), up), (event(Back, false), up)]), [true, true]);
    }

    #[test]
    fn the_other_button_the_gate_closed_and_no_button_chosen_all_pass() {
        let closed = ButtonOrder { open: false, ..BACK };
        let off = ButtonOrder { open: true, ..ButtonOrder::default() };
        for (button, order) in [(Forward, BACK), (Back, closed), (Back, off), (Back, ALT_RIGHT)] {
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
        let forward = ButtonOrder { presses: RingPresses { side: Some(Forward), click: None }, ..BACK };
        for later in [closed, off, forward] {
            let mut rules = ButtonRules::default();
            assert_eq!(run(&mut rules, &[(event(Back, true), BACK), (event(Back, false), later)]), [true, true], "{later:?}");
            assert_eq!(run(&mut rules, &[(event(Back, true), later), (event(Back, false), BACK)]), [false, false], "{later:?}");
            let steps = [(click(ChordButton::Right, true, ALT), ALT_RIGHT), (click(ChordButton::Right, false, ALT), later)];
            assert_eq!(run(&mut rules, &steps), [true, true], "{later:?}");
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
        assert!(rules.hook_put_back(|button| button == Button::Side(Back)), "pressed again meanwhile");
        assert_eq!(run(&mut rules, &[(event(Back, false), BACK)]), [false], "that press went to the app");
        assert!(!ButtonRules::default().hook_put_back(|_| false), "nothing was held");
    }
}
