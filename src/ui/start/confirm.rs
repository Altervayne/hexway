//! The inline confirm for an action that cannot be undone (sign out, restart,
//! shut down): the choice expands in place into a question and two buttons.
//! It arms 300 ms after it opens and, when an Enter opened it or went down
//! before it armed, only once that Enter is up as well. Only an input that
//! began after it armed accepts it, so a held Enter or its auto-repeat cannot
//! run it by accident. A click opens Sign out's, Restart's and Shut down's
//! with their button sliding under the pointer, so those arm only once
//! Windows' double-click time and a frame have passed: the second click of a
//! slow double click lands before then. From the power menu or the results,
//! Shift held at either click of Restart's or Shut down's names Windows'
//! other way, a restart to advanced startup or a full shutdown, until Cancel
//! or Esc closes it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::StartRun;
use crate::config::LayoutEdit;
use crate::locale::TextKey;
use crate::ui::widget::QuickAction;

/// How long a confirm waits before it can be accepted.
const ARMING_DELAY: Duration = Duration::from_millis(300);
/// A frame, added to the double-click time: a press that late is still the
/// second half of a double click.
const FRAME: Duration = Duration::from_millis(16);

/// Where a confirm was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfirmPlace {
    /// A row of the power menu.
    Menu(usize),
    /// A line of the results.
    Row(usize),
    /// A row of a context menu.
    Context(usize),
}

/// What an accepted confirm runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ConfirmAction {
    Quick(QuickAction),
    Edit(LayoutEdit),
}

/// When a confirm, or an ask, may be accepted: 300 ms after it opened, and
/// only once an Enter that opened it or went down before then is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Arming {
    opened_at: Instant,
    /// How long after opening it arms.
    delay: Duration,
    /// An Enter that went down before it armed is still down.
    awaiting_enter_up: bool,
}

impl Arming {
    /// Start arming at `now`; `enter_down` when an Enter still held opened it.
    pub(in crate::ui) fn begin(now: Instant, enter_down: bool) -> Arming {
        Arming {
            opened_at: now,
            delay: ARMING_DELAY,
            awaiting_enter_up: enter_down,
        }
    }

    /// Start arming at `now` for a confirm a click opened, under the pointer:
    /// it arms once `double_click` and a frame have passed, and never sooner
    /// than a keyboard's.
    pub(in crate::ui) fn begin_under_pointer(now: Instant, double_click: Duration) -> Arming {
        Arming {
            opened_at: now,
            delay: ARMING_DELAY.max(double_click + FRAME),
            awaiting_enter_up: false,
        }
    }

    /// The same arming, never sooner than `delay` after it opened.
    pub(in crate::ui) fn at_least(self, delay: Duration) -> Arming {
        Arming { delay: self.delay.max(delay), ..self }
    }

    /// Whether an input that began at `began` can accept it.
    pub(in crate::ui) fn is_armed(&self, began: Instant) -> bool {
        !self.awaiting_enter_up && began >= self.opened_at + self.delay
    }

    /// The same arming, opened `elapsed` earlier.
    #[cfg(test)]
    pub(in crate::ui) fn aged(self, elapsed: Duration) -> Arming {
        Arming { opened_at: self.opened_at - elapsed, ..self }
    }

    /// How far it is through its delay at `now`, from 0 to 1.
    pub(in crate::ui) fn share(&self, now: Instant) -> f32 {
        let waited = now.saturating_duration_since(self.opened_at).as_secs_f32();
        (waited / self.delay.as_secs_f32().max(f32::EPSILON)).min(1.0)
    }

    /// Enter went down at `now`. Before it arms, that Enter has to come up
    /// again before anything accepts it.
    pub(in crate::ui) fn enter_pressed(&mut self, now: Instant) {
        if !self.is_armed(now) {
            self.awaiting_enter_up = true;
        }
    }

    /// Enter came up. Reports whether that changed anything.
    pub(in crate::ui) fn enter_released(&mut self) -> bool {
        std::mem::replace(&mut self.awaiting_enter_up, false)
    }

    /// When it arms, while it has not yet.
    pub(in crate::ui) fn arms_at(&self) -> Option<Instant> {
        let at = self.opened_at + self.delay;
        (Instant::now() < at).then_some(at)
    }
}

/// Whether Shift changes `action`: Shut down shuts down fully, Restart goes
/// to advanced startup. Every other action ignores it.
pub(super) fn shift_changes(action: QuickAction) -> bool {
    matches!(action, QuickAction::Restart | QuickAction::ShutDown)
}

/// Whether Shift counts in a confirm opened at `place`: the power menu's
/// and the results', never a context menu's.
pub(super) fn shift_counts_at(place: ConfirmPlace) -> bool {
    matches!(place, ConfirmPlace::Menu(_) | ConfirmPlace::Row(_))
}

/// The question the confirm for `action` asks with Shift held, naming
/// Windows' other way; `None` for an action Shift does not change.
pub(super) fn shifted_question(action: QuickAction) -> Option<TextKey> {
    match action {
        QuickAction::ShutDown => Some(TextKey::new("action.shut_down_full_question")),
        QuickAction::Restart => Some(TextKey::new("action.restart_recovery_question")),
        _ => None,
    }
}

/// What accepting a confirm for `action` runs, `shifted` once Shift was held
/// at either of its clicks.
pub(super) fn confirmed_run(action: QuickAction, shifted: bool) -> StartRun {
    match shifted && shift_changes(action) {
        true => StartRun::ShiftedPower(action),
        false => StartRun::Quick(action),
    }
}

/// An open confirm.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Confirm {
    pub(super) action: ConfirmAction,
    /// The button's verb: "Shut down".
    pub(super) verb: String,
    pub(super) question: String,
    pub(super) place: ConfirmPlace,
    /// Shift was held as it opened, and it names Windows' other way until
    /// it closes: letting Shift go never undoes it.
    pub(super) shifted: bool,
    arming: Arming,
}

impl Confirm {
    /// Open a confirm; `enter_down` when an Enter that is still held opened it.
    pub(super) fn open(
        action: ConfirmAction,
        verb: &str,
        question: &str,
        place: ConfirmPlace,
        enter_down: bool,
    ) -> Confirm {
        Confirm {
            action,
            verb: verb.to_owned(),
            question: question.to_owned(),
            place,
            shifted: false,
            arming: Arming::begin(Instant::now(), enter_down),
        }
    }

    /// Open a confirm a click opened, under the pointer (`Arming::begin_under_pointer`).
    pub(super) fn open_under_pointer(
        action: ConfirmAction,
        verb: &str,
        question: &str,
        place: ConfirmPlace,
        double_click: Duration,
    ) -> Confirm {
        Confirm {
            arming: Arming::begin_under_pointer(Instant::now(), double_click),
            ..Confirm::open(action, verb, question, place, false)
        }
    }

    /// The same confirm, naming Windows' other way when `shifted`.
    pub(super) fn with_shift(self, shifted: bool) -> Confirm {
        Confirm { shifted, ..self }
    }

    /// Whether an input that began at `began` can accept it.
    pub(super) fn is_armed(&self, began: Instant) -> bool {
        self.arming.is_armed(began)
    }

    /// Enter went down at `now`.
    pub(super) fn enter_pressed(&mut self, now: Instant) {
        self.arming.enter_pressed(now);
    }

    /// Enter came up. Reports whether that changed anything.
    pub(super) fn enter_released(&mut self) -> bool {
        self.arming.enter_released()
    }

    /// When it arms, while it has not yet.
    pub(super) fn arms_at(&self) -> Option<Instant> {
        self.arming.arms_at()
    }

    /// Move the moment it opened back by `elapsed`, as if that much time had
    /// passed.
    #[cfg(test)]
    pub(super) fn age(&mut self, elapsed: Duration) {
        self.arming.opened_at -= elapsed;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ARMING_DELAY, Confirm, ConfirmAction, ConfirmPlace};
    use crate::ui::widget::QuickAction;
    use std::time::Instant;

    #[test]
    fn a_confirm_arms_only_after_its_delay() {
        let confirm = Confirm::open(
            ConfirmAction::Quick(QuickAction::Lock),
            "Lock",
            "Lock?",
            ConfirmPlace::Menu(0),
            false,
        );
        let now = Instant::now();
        assert!(!confirm.is_armed(now - ARMING_DELAY));
        assert!(confirm.is_armed(now + ARMING_DELAY));
    }

    #[test]
    fn a_confirm_a_click_opened_arms_after_the_double_click_time_and_a_frame() {
        let double_click = std::time::Duration::from_millis(500);
        let confirm = Confirm::open_under_pointer(
            ConfirmAction::Quick(QuickAction::SignOut),
            "Sign out",
            "Sign out?",
            ConfirmPlace::Context(0),
            double_click,
        );
        let now = Instant::now();
        assert!(!confirm.is_armed(now + ARMING_DELAY));
        assert!(!confirm.is_armed(now + std::time::Duration::from_millis(510)));
        assert!(confirm.is_armed(now + std::time::Duration::from_millis(520)));
        let quick = Confirm::open_under_pointer(
            ConfirmAction::Quick(QuickAction::Restart),
            "Restart",
            "Restart?",
            ConfirmPlace::Menu(0),
            std::time::Duration::from_millis(100),
        );
        assert!(!quick.is_armed(now + std::time::Duration::from_millis(200)), "never sooner than 300 ms");
    }

    #[test]
    fn a_confirm_an_enter_opened_arms_only_once_that_enter_is_up() {
        let mut confirm = Confirm::open(
            ConfirmAction::Quick(QuickAction::Restart),
            "Restart",
            "Restart?",
            ConfirmPlace::Row(0),
            true,
        );
        let later = Instant::now() + ARMING_DELAY * 2;
        assert!(!confirm.is_armed(later));
        assert!(confirm.enter_released());
        assert!(!confirm.enter_released());
        assert!(confirm.is_armed(later));
    }

    use super::super::start_tests::{opened, press};
    use super::super::{Start, StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent, StartRun, Target};
    use super::{confirmed_run, shift_changes, shift_counts_at, shifted_question};
    use crate::render::{LogicalPoint, LogicalRect};

    const ROW: LogicalRect = LogicalRect { left: 0.0, top: 100.0, right: 300.0, bottom: 140.0 };
    const YES: LogicalRect = LogicalRect { left: 0.0, top: 150.0, right: 200.0, bottom: 180.0 };

    /// A click at `rect`'s middle, Shift held or not.
    fn click(start: &mut Start, rect: LogicalRect, shift: bool) -> StartAction {
        let position = LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 };
        let modifiers = StartModifiers { shift, ..StartModifiers::default() };
        let button = StartButton::Primary;
        start.on_pointer(StartPointerEvent::Pressed { position, button, modifiers, touch: false });
        start.on_pointer(StartPointerEvent::Released { position, button, modifiers }).action
    }

    /// Let the open confirm arm, and the next click begin after it did.
    fn armed(start: &mut Start) {
        if let Some(confirm) = start.confirm.as_mut() {
            confirm.age(std::time::Duration::from_secs(2));
        }
    }

    /// Start with its power menu open on `row`'s confirm drawn under it.
    fn power_menu_on(row: usize) -> Start {
        let mut start = opened(Vec::new());
        start.toggle_power_menu();
        start.hits = vec![(ROW, Target::MenuRow(row)), (YES, Target::ConfirmYes)];
        start
    }

    fn question(start: &Start) -> String {
        start.confirm.as_ref().map(|confirm| confirm.question.clone()).unwrap_or_default()
    }

    #[test]
    fn shift_names_windows_other_way_for_restart_and_shut_down_only() {
        assert_eq!(confirmed_run(QuickAction::ShutDown, true), StartRun::ShiftedPower(QuickAction::ShutDown));
        assert_eq!(confirmed_run(QuickAction::Restart, true), StartRun::ShiftedPower(QuickAction::Restart));
        for action in [QuickAction::Restart, QuickAction::ShutDown, QuickAction::SignOut, QuickAction::Sleep, QuickAction::Hibernate] {
            assert_eq!(confirmed_run(action, false), StartRun::Quick(action));
        }
        for ignores in [QuickAction::SignOut, QuickAction::Sleep, QuickAction::Hibernate] {
            assert!(!shift_changes(ignores) && shifted_question(ignores).is_none(), "{ignores:?}");
            assert_eq!(confirmed_run(ignores, true), StartRun::Quick(ignores), "{ignores:?} ignores Shift");
        }
        assert!(shift_counts_at(ConfirmPlace::Menu(2)) && shift_counts_at(ConfirmPlace::Row(1)));
        assert!(!shift_counts_at(ConfirmPlace::Context(0)), "a context menu's confirm takes no Shift");
    }

    #[test]
    fn a_shift_click_on_a_power_row_asks_the_other_way_and_stays_so_until_esc() {
        // Sleep, Restart, Shut down: no hibernate here.
        let mut start = power_menu_on(1);
        click(&mut start, ROW, true);
        assert_eq!(question(&start), "Restart to advanced startup?");
        armed(&mut start);
        let ran = click(&mut start, YES, false);
        assert_eq!(ran, StartAction::Run(StartRun::ShiftedPower(QuickAction::Restart)), "letting Shift go never undoes it");
        let mut start = power_menu_on(2);
        click(&mut start, ROW, true);
        assert_eq!(question(&start), "Shut down completely?");
        start.on_key(press(StartKey::Escape, false));
        assert!(start.confirm.is_none(), "Esc closes it");
        start.power_menu_open = true;
        click(&mut start, ROW, false);
        assert_eq!(question(&start), "Shut down?", "opened again without Shift: the plain way");
        armed(&mut start);
        assert_eq!(click(&mut start, YES, false), StartAction::Run(StartRun::Quick(QuickAction::ShutDown)));
    }

    #[test]
    fn a_shift_click_on_the_confirm_s_button_counts_too_and_sleep_ignores_shift() {
        let mut start = power_menu_on(2);
        click(&mut start, ROW, false);
        assert_eq!(question(&start), "Shut down?", "rows and questions never change for a Shift not yet held");
        armed(&mut start);
        assert_eq!(click(&mut start, YES, true), StartAction::Run(StartRun::ShiftedPower(QuickAction::ShutDown)));
        let mut start = power_menu_on(0);
        assert_eq!(click(&mut start, ROW, true), StartAction::Run(StartRun::Quick(QuickAction::Sleep)));
    }

    #[test]
    fn shift_enter_on_a_result_asks_the_other_way() {
        let mut start = opened(Vec::new());
        for character in "restart".chars() {
            start.on_key(StartKeyEvent::Character(character));
        }
        let shift = StartModifiers { shift: true, ..StartModifiers::default() };
        start.on_key(StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: shift, repeat: false });
        assert_eq!(question(&start), "Restart to advanced startup?");
        start.on_key(StartKeyEvent::Released(StartKey::Enter));
        armed(&mut start);
        let ran = start.on_key(press(StartKey::Enter, false)).action;
        assert_eq!(ran, StartAction::Run(StartRun::ShiftedPower(QuickAction::Restart)));
    }
}
