//! The open text box's caret blink. While the box is open in the window in
//! front, the caret shows and hides each half period of the system's blink,
//! and goes solid again on each key or press that moves it. It rests solid
//! after a few seconds untouched, as the other carets of the app do, and the
//! timer stops with it: no timer runs while nothing is being edited, nor
//! while the system or the motion setting keeps carets still.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::EditorView;

/// How long after the last key or press the caret stops blinking.
const STEADY_AFTER: Duration = Duration::from_secs(5);

/// What the window's caret timer is to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretTimer {
    /// Run, or run again from now, each `Duration`.
    Start(Duration),
    Stop,
    /// Leave it as it is.
    Keep,
}

/// The blink's state: whether the caret is in its hidden half, the half
/// period the timer runs at while it runs, and how long it has blinked since
/// the last wake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct CaretBlink {
    hidden: bool,
    running: Option<Duration>,
    blinked: Duration,
}

impl CaretBlink {
    /// Whether the caret is drawn now.
    pub fn shown(&self) -> bool {
        !self.hidden
    }

    /// The caret moved, the text changed, or the box opened or closed: the
    /// caret shows solid. While `editing`, a blink of `half_period` starts
    /// over from now; with no blink, or nothing edited, the timer stops.
    pub fn wake(&mut self, editing: bool, half_period: Option<Duration>) -> CaretTimer {
        (self.hidden, self.blinked) = (false, Duration::ZERO);
        match half_period.filter(|period| editing && !period.is_zero()) {
            Some(period) => {
                self.running = Some(period);
                CaretTimer::Start(period)
            }
            None if self.running.take().is_some() => CaretTimer::Stop,
            None => CaretTimer::Keep,
        }
    }

    /// The timer fired. While `editing` the caret flips, until it has
    /// blinked long enough untouched; then, or with nothing edited, it shows
    /// solid and the timer stops.
    pub fn tick(&mut self, editing: bool) -> CaretTimer {
        match self.running {
            Some(period) if editing && self.blinked < STEADY_AFTER => {
                self.hidden = !self.hidden;
                self.blinked += period;
                CaretTimer::Keep
            }
            _ => {
                (self.hidden, self.running) = (false, None);
                CaretTimer::Stop
            }
        }
    }
}

impl EditorView {
    /// The open box's caret moved, or the box opened or closed, with a box
    /// `editing` in the window in front: what the caret timer is to do.
    pub fn wake_caret(&mut self, editing: bool, half_period: Option<Duration>) -> CaretTimer {
        self.blink.wake(editing, half_period)
    }

    /// The caret timer fired, a box `editing` or not: what it is to do next,
    /// and whether the caret showed or hid, so the window draws again.
    pub fn tick_caret(&mut self, editing: bool) -> (CaretTimer, bool) {
        let shown = self.blink.shown();
        let timer = self.blink.tick(editing);
        (timer, self.blink.shown() != shown)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{CaretBlink, CaretTimer, STEADY_AFTER};
    use crate::config::EditorState;
    use crate::ui::snap_editor::EditorView;

    const HALF: Duration = Duration::from_millis(530);

    #[test]
    fn only_a_tick_that_shows_or_hides_the_caret_draws_again() {
        let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        view.wake_caret(true, Some(HALF));
        assert_eq!(view.tick_caret(true), (CaretTimer::Keep, true), "hidden");
        assert_eq!(view.tick_caret(true), (CaretTimer::Keep, true), "shown");
        assert_eq!(view.tick_caret(false), (CaretTimer::Stop, false), "already shown: the stop draws nothing");
        view.wake_caret(true, Some(HALF));
        view.tick_caret(true);
        assert_eq!(view.tick_caret(false), (CaretTimer::Stop, true), "a stop from hidden shows it");
    }

    #[test]
    fn editing_starts_the_timer_and_each_tick_flips_the_caret() {
        let mut blink = CaretBlink::default();
        assert_eq!(blink.wake(true, Some(HALF)), CaretTimer::Start(HALF));
        assert!(blink.shown());
        assert_eq!(blink.tick(true), CaretTimer::Keep);
        assert!(!blink.shown(), "the first tick hides it");
        assert_eq!(blink.tick(true), CaretTimer::Keep);
        assert!(blink.shown(), "the next shows it");
    }

    #[test]
    fn input_makes_the_caret_solid_and_restarts_its_period() {
        let mut blink = CaretBlink::default();
        blink.wake(true, Some(HALF));
        blink.tick(true);
        assert!(!blink.shown());
        assert_eq!(blink.wake(true, Some(HALF)), CaretTimer::Start(HALF), "the period starts over");
        assert!(blink.shown(), "solid right after a key");
    }

    #[test]
    fn no_timer_runs_while_nothing_is_edited_or_the_caret_does_not_blink() {
        let mut blink = CaretBlink::default();
        assert_eq!(blink.wake(false, Some(HALF)), CaretTimer::Keep, "never started");
        assert_eq!(blink.wake(true, None), CaretTimer::Keep, "the system keeps carets still");
        blink.wake(true, Some(HALF));
        blink.tick(true);
        assert_eq!(blink.wake(false, Some(HALF)), CaretTimer::Stop, "the box closed");
        assert!(blink.shown());
        blink.wake(true, Some(HALF));
        assert_eq!(blink.tick(false), CaretTimer::Stop, "a tick after editing ended stops it");
        assert_eq!(blink.tick(true), CaretTimer::Stop, "a late tick of a stopped timer stops it again");
        assert!(blink.shown());
    }

    #[test]
    fn the_caret_rests_solid_after_a_while_untouched() {
        let mut blink = CaretBlink::default();
        blink.wake(true, Some(HALF));
        let ticks = STEADY_AFTER.as_millis().div_ceil(HALF.as_millis()) as usize;
        for _ in 0..ticks {
            assert_eq!(blink.tick(true), CaretTimer::Keep);
        }
        assert_eq!(blink.tick(true), CaretTimer::Stop);
        assert!(blink.shown(), "it rests shown");
    }
}
