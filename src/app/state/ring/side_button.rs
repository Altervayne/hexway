//! The mouse side button that opens the ring. Its hook runs only while the
//! setting names a button; off, no thread runs and both buttons reach the apps
//! untouched. The hook takes a press only while its gate is open, and the gate
//! is told here, whenever something it depends on changes and once a second in
//! case a change went unheard: the callback never asks. A press it takes is
//! seen through to its release whatever changes meanwhile. Every mouse move
//! passes a hook, so while a fullscreen app keeps the gate closed the hook goes
//! too, and comes back with the gate. A hook Windows refused is tried again.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::gate::{OpenFacts, may_open};
use crate::app::state::AppState;
use crate::config;
use crate::platform::{RingButtonHook, RingHeard, RingInput, SideButton, fullscreen_app_front};

/// How long after the hook went unheard it is asked for again.
const TRY_AGAIN: Duration = Duration::from_secs(30);

/// How long a fullscreen app is in front before the hook goes: a glance at one
/// does not end it.
const FULLSCREEN_REST: Duration = Duration::from_secs(2);

/// Whether the hook may take a press now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Open,
    Closed,
    /// Closed, as a fullscreen app is in front and keeps the button.
    Fullscreen,
}

/// The hook as this file drives it, faked in tests.
pub(super) trait ButtonHook {
    /// Hear this button, or none. Returns `false` when no hook can run.
    fn choose(&mut self, button: Option<SideButton>) -> bool;
    fn set_gate(&mut self, open: bool);
    fn take(&self) -> Vec<RingHeard>;
}

impl ButtonHook for RingButtonHook {
    fn choose(&mut self, button: Option<SideButton>) -> bool {
        RingButtonHook::choose(self, button)
    }

    fn set_gate(&mut self, open: bool) {
        RingButtonHook::set_gate(self, open);
    }

    fn take(&self) -> Vec<RingHeard> {
        RingButtonHook::take(self)
    }
}

/// The side button's hook and what it was last told.
pub(super) struct ButtonWatch<Hook = RingButtonHook> {
    /// Made the first time a button is chosen.
    hook: Option<Hook>,
    chosen: Option<SideButton>,
    /// When the hook last could not run or went unheard.
    unheard: Option<Instant>,
    /// Since when a fullscreen app keeps the gate closed.
    fullscreen: Option<Instant>,
    /// The hook was let go for that app.
    resting: bool,
    /// A press it took is not known to have ended.
    pressed: bool,
}

impl<Hook> Default for ButtonWatch<Hook> {
    fn default() -> ButtonWatch<Hook> {
        ButtonWatch { hook: None, chosen: None, unheard: None, fullscreen: None, resting: false, pressed: false }
    }
}

impl<Hook: ButtonHook> ButtonWatch<Hook> {
    /// Hear `button` from now on, its presses taken while the `gate` is open.
    /// With `None` the hook goes once a press it took is released; none is made
    /// for that.
    fn follow(&mut self, button: Option<SideButton>, gate: Gate, now: Instant, make: impl FnOnce() -> Hook) {
        self.chosen = button;
        if button.is_none() && self.hook.is_none() {
            return;
        }
        self.hook.get_or_insert_with(make);
        // A hook at rest stays there until the gate opens.
        if button.is_none() || !self.resting {
            self.resting = false;
            self.ask(button, now);
        }
        self.set_gate(gate, now);
    }

    /// Ask the hook for `button`, noting a refusal.
    fn ask(&mut self, button: Option<SideButton>, now: Instant) {
        let runs = self.hook.as_mut().is_none_or(|hook| hook.choose(button));
        self.unheard = (!runs).then_some(now);
    }

    /// Whether a button is chosen, so the gate matters.
    fn hears(&self) -> bool {
        self.chosen.is_some()
    }

    /// Tell the hook its `gate`, and let it rest while a fullscreen app keeps
    /// it closed, once no press it took is held.
    fn set_gate(&mut self, gate: Gate, now: Instant) {
        if let Some(hook) = &mut self.hook {
            hook.set_gate(gate == Gate::Open);
        }
        if gate != Gate::Fullscreen {
            self.fullscreen = None;
            if std::mem::take(&mut self.resting) {
                self.ask(self.chosen, now);
            }
            return;
        }
        let since = *self.fullscreen.get_or_insert(now);
        let long = now.saturating_duration_since(since) >= FULLSCREEN_REST;
        if long && self.hears() && !self.resting && !self.pressed {
            self.ask(None, now);
            self.resting = true;
        }
    }

    /// The hook may be gone, or was for a while.
    pub(super) fn went_unheard(&mut self, now: Instant) {
        self.unheard = Some(now);
    }

    /// Whether the hook is due to be asked for again.
    fn try_due(&self, now: Instant) -> bool {
        self.hears() && !self.resting && self.unheard.is_some_and(|since| now.saturating_duration_since(since) >= TRY_AGAIN)
    }

    /// What was heard since the last take. The button's release lets this
    /// process switch the foreground for this turn.
    pub(super) fn take(&mut self) -> Vec<RingHeard> {
        let heard = self.hook.as_ref().map(Hook::take).unwrap_or_default();
        if let Some(last) = heard.last() {
            self.pressed = matches!(last.input, RingInput::ButtonDown(_));
        }
        heard
    }

    /// Take no new press, and let the hook go once none is held.
    pub(super) fn let_go(&mut self) {
        self.chosen = None;
        if let Some(hook) = &mut self.hook {
            hook.set_gate(false);
            hook.choose(None);
        }
    }
}

/// The button the setting names, as the hook knows it.
fn chosen_button(setting: config::SideButton) -> Option<SideButton> {
    match setting {
        config::SideButton::Off => None,
        config::SideButton::Back => Some(SideButton::Back),
        config::SideButton::Forward => Some(SideButton::Forward),
    }
}

impl AppState {
    /// Bring the side button's hook in step with the setting, and with a quit.
    pub(in crate::app::state) fn sync_side_button(&mut self) {
        if self.role.is_module() {
            return;
        }
        let setting = self.settings.effective.ring.side_button;
        let button = chosen_button(setting).filter(|_| !self.screen_tool.quitting());
        let gate = if button.is_some() { self.side_gate() } else { Gate::Closed };
        let host = self.host.handle();
        self.ring.side_button.follow(button, gate, Instant::now(), || RingButtonHook::new(host.worker_poster()));
    }

    /// Something the gate depends on changed, or may have.
    pub(in crate::app::state) fn follow_side_gate(&mut self) {
        if self.ring.side_button.hears() {
            let gate = self.side_gate();
            self.ring.side_button.set_gate(gate, Instant::now());
        }
    }

    /// Whether a press of the button may open a ring now, and why not.
    fn side_gate(&self) -> Gate {
        if fullscreen_app_front() {
            Gate::Fullscreen
        } else if may_open(OpenFacts::at(self, false)) {
            Gate::Open
        } else {
            Gate::Closed
        }
    }

    /// The clock's tick: a hook that went unheard is asked for again when due.
    pub(in crate::app::state) fn tick_side_button(&mut self) {
        if self.ring.side_button.try_due(Instant::now()) {
            return self.sync_side_button();
        }
        self.follow_side_gate();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ButtonHook, ButtonWatch, FULLSCREEN_REST, Gate, TRY_AGAIN, chosen_button};
    use crate::config;
    use crate::platform::{PhysicalPoint, RingHeard, RingInput, SideButton};
    use std::time::{Duration, Instant};

    const BACK: Option<SideButton> = Some(SideButton::Back);

    /// A hook that notes what it was told, and may refuse to run.
    #[derive(Default)]
    struct Hook {
        told: Vec<String>,
        refuses: bool,
        heard: Vec<RingInput>,
    }

    impl ButtonHook for Hook {
        fn choose(&mut self, button: Option<SideButton>) -> bool {
            self.told.push(format!("{button:?}"));
            !self.refuses
        }

        fn set_gate(&mut self, open: bool) {
            self.told.push(format!("gate {open}"));
        }

        fn take(&self) -> Vec<RingHeard> {
            self.heard.iter().map(|input| RingHeard { at: Duration::ZERO, input: *input }).collect()
        }
    }

    /// What the hook was told since the last look, the gate apart.
    fn chosen(watch: &mut ButtonWatch<Hook>) -> Vec<String> {
        let told = watch.hook.as_mut().map(|hook| std::mem::take(&mut hook.told)).unwrap_or_default();
        told.into_iter().filter(|word| !word.starts_with("gate")).collect()
    }

    /// A watch of Back behind an open gate, its hook running.
    fn running(now: Instant) -> ButtonWatch<Hook> {
        let mut watch = ButtonWatch::default();
        watch.follow(BACK, Gate::Open, now, Hook::default);
        assert_eq!(chosen(&mut watch), ["Some(Back)"]);
        watch
    }

    #[test]
    fn off_makes_no_hook_and_nothing_else_does() {
        let now = Instant::now();
        let mut watch = ButtonWatch::<Hook>::default();
        watch.follow(None, Gate::Open, now, || panic!("no hook is made"));
        watch.set_gate(Gate::Open, now);
        watch.set_gate(Gate::Fullscreen, now + FULLSCREEN_REST);
        watch.let_go();
        assert!(watch.hook.is_none() && !watch.hears() && watch.take().is_empty());
        assert_eq!(chosen_button(config::SideButton::default()), None, "off by default");
    }

    #[test]
    fn the_hook_follows_the_setting_and_the_gate_and_a_quit_closes_the_gate_first() {
        let now = Instant::now();
        let mut watch = ButtonWatch::default();
        watch.follow(chosen_button(config::SideButton::Back), Gate::Closed, now, Hook::default);
        watch.set_gate(Gate::Open, now);
        watch.follow(chosen_button(config::SideButton::Forward), Gate::Open, now, || panic!("one hook serves the run"));
        let told = std::mem::take(&mut watch.hook.as_mut().expect("made").told);
        assert_eq!(told, ["Some(Back)", "gate false", "gate true", "Some(Forward)", "gate true"]);
        watch.let_go();
        assert_eq!(watch.hook.as_ref().expect("kept").told, ["gate false", "None"]);
        assert!(!watch.hears());
        let mut watch = running(now);
        watch.follow(None, Gate::Closed, now, || panic!("one hook serves the run"));
        assert_eq!(chosen(&mut watch), ["None"]);
    }

    #[test]
    fn a_fullscreen_app_in_front_for_two_seconds_ends_the_hook_until_the_gate_opens() {
        let now = Instant::now();
        let mut watch = running(now);
        watch.set_gate(Gate::Fullscreen, now);
        watch.set_gate(Gate::Fullscreen, now + FULLSCREEN_REST - Duration::from_millis(1));
        assert!(chosen(&mut watch).is_empty(), "a glance");
        watch.set_gate(Gate::Open, now + FULLSCREEN_REST);
        watch.set_gate(Gate::Fullscreen, now + FULLSCREEN_REST);
        assert!(chosen(&mut watch).is_empty(), "counted afresh");
        let later = now + FULLSCREEN_REST * 2;
        watch.set_gate(Gate::Fullscreen, later);
        watch.set_gate(Gate::Fullscreen, later + TRY_AGAIN);
        assert_eq!(chosen(&mut watch), ["None"], "once");
        watch.follow(Some(SideButton::Forward), Gate::Fullscreen, later, || panic!("one hook serves the run"));
        assert!(chosen(&mut watch).is_empty() && !watch.try_due(later + TRY_AGAIN * 2), "a settings change leaves it at rest");
        watch.set_gate(Gate::Open, later);
        assert_eq!(chosen(&mut watch), ["Some(Forward)"], "the button chosen meanwhile");
    }

    #[test]
    fn a_press_still_held_keeps_the_hook_under_a_fullscreen_app_until_its_release() {
        let now = Instant::now();
        let place = PhysicalPoint { x: 0, y: 0 };
        for end in [RingInput::ButtonUp(place), RingInput::ButtonUnheard] {
            let mut watch = running(now);
            watch.hook.as_mut().expect("made").heard = vec![RingInput::ButtonDown(place)];
            watch.take();
            watch.set_gate(Gate::Fullscreen, now);
            watch.set_gate(Gate::Fullscreen, now + FULLSCREEN_REST * 3);
            assert!(chosen(&mut watch).is_empty(), "{end:?}");
            watch.hook.as_mut().expect("made").heard = vec![end];
            watch.take();
            watch.set_gate(Gate::Fullscreen, now + FULLSCREEN_REST * 3);
            assert_eq!(chosen(&mut watch), ["None"], "{end:?}");
        }
    }

    #[test]
    fn a_hook_refused_or_gone_unheard_is_asked_for_again_after_half_a_minute() {
        let now = Instant::now();
        let refusing = || Hook { refuses: true, ..Hook::default() };
        let mut watch = ButtonWatch::default();
        watch.follow(BACK, Gate::Open, now, refusing);
        assert!(!watch.try_due(now + TRY_AGAIN - Duration::from_millis(1)) && watch.try_due(now + TRY_AGAIN));
        watch.follow(BACK, Gate::Open, now + TRY_AGAIN, refusing);
        assert!(!watch.try_due(now + TRY_AGAIN), "refused again, it waits again");
        let mut watch = running(now);
        assert!(!watch.try_due(now + TRY_AGAIN), "it runs");
        watch.went_unheard(now);
        assert!(watch.try_due(now + TRY_AGAIN));
        watch.let_go();
        assert!(!watch.try_due(now + TRY_AGAIN), "not once it is off");
    }
}
