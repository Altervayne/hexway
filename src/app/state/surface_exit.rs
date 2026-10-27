//! How a surface leaves: it hands the focus back first when it still holds
//! it, so the window under it is live from the exit's first frame; it stops
//! taking activation and lets clicks through; then it fades and settles back
//! toward its bar while nothing waits on it, and hides once the fade has run.
//! Every exit under way is booked on the one exit timer. A reopen mid-exit
//! turns it back from where it is. A display change, a lost render device, or
//! a new scale on an exiting window ends every exit at once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::start_close::ExitStep;
use super::start_lifecycle::toward_bar;
use super::timers::EXIT_TIMER;
use crate::platform::{ForeignWindow, return_focus};
use crate::render::{Easing, MotionScale, Presence, Timing};

/// A panel's exit, shorter than its entry, and how far it settles back.
const PANEL_EXIT: Timing = Timing::new(120, Easing::Accelerate);
const PANEL_SETTLE: f32 = 4.0;

/// A surface that leaves with an exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceId {
    Start,
}

/// Where the foreground goes as a surface closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReturnTarget {
    /// Back to the window the surface opened over.
    Window,
    /// No window to go back to is known.
    Nowhere,
    /// Something else takes it at once: a launch, or another of Hexway's
    /// windows opening.
    HandedOver,
}

/// How a surface closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClosePlan {
    /// Leave with the exit, the focus handed back first when owed.
    ExitAfterFocus { return_focus: bool },
    /// Hide at once.
    HideNow,
}

/// How a surface closes under `motion`, `still_foreground` or not, with the
/// foreground going to `return_target`. A surface that holds the foreground
/// with nowhere to give it hides at once, so Windows chooses as it always
/// did; with animations off every close is at once.
pub(super) fn close_plan(motion: MotionScale, still_foreground: bool, return_target: ReturnTarget) -> ClosePlan {
    match (motion, still_foreground, return_target) {
        (MotionScale::Off, _, _) | (_, true, ReturnTarget::Nowhere) => ClosePlan::HideNow,
        (_, true, ReturnTarget::Window) => ClosePlan::ExitAfterFocus { return_focus: true },
        (_, _, _) => ClosePlan::ExitAfterFocus { return_focus: false },
    }
}

/// How a surface still leaving opens again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReopenPlan {
    /// Turn the exit back, from where it is.
    Reverse,
    /// The window is wanted for something else: the exit ends first.
    FinishThenOpen,
}

/// How a window leaving as `exiting_kind` opens as `opening_kind`.
pub(super) fn reopen_plan<Kind: PartialEq>(exiting_kind: Kind, opening_kind: Kind) -> ReopenPlan {
    if exiting_kind == opening_kind { ReopenPlan::Reverse } else { ReopenPlan::FinishThenOpen }
}

/// The exits under way, and when each ends.
#[derive(Debug, Default)]
pub(super) struct ExitBook {
    exits: Vec<(SurfaceId, Instant)>,
}

impl ExitBook {
    /// Book `id`'s exit to end at `due`, in place of one it had.
    pub(super) fn begin(&mut self, id: SurfaceId, due: Instant) {
        self.cancel(id);
        self.exits.push((id, due));
    }

    /// Drop `id`'s exit. Returns whether it had one.
    pub(super) fn cancel(&mut self, id: SurfaceId) -> bool {
        let before = self.exits.len();
        self.exits.retain(|(booked, _)| *booked != id);
        self.exits.len() != before
    }

    /// The exits ended by `now`, taken from the book.
    pub(super) fn due(&mut self, now: Instant) -> Vec<SurfaceId> {
        let ended: Vec<SurfaceId> = self.exits.iter().filter(|(_, due)| *due <= now).map(|(id, _)| *id).collect();
        self.exits.retain(|(_, due)| *due > now);
        ended
    }

    /// How long after `now` the next exit ends, while one is under way.
    pub(super) fn next_wake(&self, now: Instant) -> Option<Duration> {
        self.exits.iter().map(|(_, due)| due.saturating_duration_since(now)).min()
    }

    /// Every surface leaving.
    pub(super) fn leaving(&self) -> Vec<SurfaceId> {
        self.exits.iter().map(|(id, _)| *id).collect()
    }
}

impl AppState {
    /// Begin `id`'s exit: the focus goes back to `return_to` first, then a
    /// surface that `activates` stops taking activation; clicks pass through
    /// it, and it fades back toward its bar. Returns whether the exit began;
    /// when it did not, the caller hides the surface at once.
    pub(super) fn begin_exit(&mut self, id: SurfaceId, activates: bool, return_to: Option<ForeignWindow>) -> bool {
        match id {
            SurfaceId::Start => {
                // Leaving before the focus goes, so the deactivation it
                // brings finds Start already closing.
                self.start.closing = true;
                return_to.into_iter().for_each(return_focus);
                self.step_start_exit(ExitStep::Begin, activates);
                let edge = self.start.opened_from.and_then(|bar| self.bar_for(bar)).map(|bar| bar.spec.edge);
                let instance = &mut self.start;
                instance.start.begin_closing();
                let leave = Presence::LeaveTo { offset: toward_bar(edge, PANEL_SETTLE), timing: PANEL_EXIT };
                let motion = self.motion_scale;
                let left = instance
                    .surface
                    .set_presence(leave, motion)
                    .and_then(|()| instance.shadow_surface.set_presence(leave, motion))
                    .and_then(|()| instance.surface.commit());
                if left.is_err() {
                    return false;
                }
                let now = Instant::now();
                let due = now + self.start.surface.presence_remaining(now);
                self.exits.begin(id, due);
                // The Start button's open look goes as the exit starts.
                if let Some(window) = self.start.opened_from.take() {
                    self.mark_start_open_on(window, false);
                }
                self.refresh_window_lists();
            }
        }
        self.arm_exit_timer();
        true
    }

    /// Turn `id`'s exit back for a reopen: its booking goes, and it takes
    /// clicks and, when it `activates`, activation again at once.
    pub(super) fn cancel_exit(&mut self, id: SurfaceId, activates: bool) {
        self.exits.cancel(id);
        let SurfaceId::Start = id;
        self.step_start_exit(ExitStep::Reverse, activates);
        self.arm_exit_timer();
    }

    /// End `id`'s exit now: it hides. Nothing happens for a surface already
    /// hidden.
    pub(super) fn finish_exit(&mut self, id: SurfaceId) {
        self.exits.cancel(id);
        if id == SurfaceId::Start && self.start.visible {
            self.hide_start_now();
        }
        self.arm_exit_timer();
    }

    /// End every exit under way at once.
    pub(super) fn finish_all_exits(&mut self) {
        for id in self.exits.leaving() {
            self.finish_exit(id);
        }
    }

    /// The exit timer fired: every exit that ran its course hides.
    pub(super) fn on_exit_timer(&mut self) {
        self.host.handle().stop_timer(EXIT_TIMER);
        for id in self.exits.due(Instant::now()) {
            self.finish_exit(id);
        }
        self.arm_exit_timer();
    }

    /// Wake for the next exit to end, or not at all once none is under way.
    fn arm_exit_timer(&mut self) {
        let host = self.host.handle();
        match self.exits.next_wake(Instant::now()) {
            // With no timer to end them, the exits end now.
            Some(wait) if host.start_interval_timer(EXIT_TIMER, wait.max(Duration::from_millis(1))).is_err() => {
                self.finish_all_exits();
            }
            Some(_) => {}
            None => host.stop_timer(EXIT_TIMER),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClosePlan, ExitBook, ReopenPlan, ReturnTarget, SurfaceId, close_plan, reopen_plan};
    use crate::render::MotionScale;
    use std::time::{Duration, Instant};

    #[test]
    fn the_focus_goes_back_first_when_owed_and_a_surface_with_nowhere_to_give_it_hides_at_once() {
        let exit = |return_focus| ClosePlan::ExitAfterFocus { return_focus };
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::Window), exit(true), "Esc, a bar press");
        assert_eq!(close_plan(MotionScale::Full, false, ReturnTarget::Window), exit(false), "a click away took it");
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::HandedOver), exit(false), "a launch takes it");
        assert_eq!(close_plan(MotionScale::Full, true, ReturnTarget::Nowhere), ClosePlan::HideNow);
        assert_eq!(close_plan(MotionScale::Full, false, ReturnTarget::Nowhere), exit(false));
        assert_eq!(close_plan(MotionScale::Reduced, true, ReturnTarget::Window), exit(true), "fades still run");
        for target in [ReturnTarget::Window, ReturnTarget::Nowhere, ReturnTarget::HandedOver] {
            assert_eq!(close_plan(MotionScale::Off, false, target), ClosePlan::HideNow, "animations off");
        }
    }

    #[test]
    fn the_book_wakes_for_the_next_exit_and_hands_back_each_one_due() {
        assert_eq!(reopen_plan("start", "start"), ReopenPlan::Reverse, "the same kind turns back");
        assert_eq!(reopen_plan("calendar", "media"), ReopenPlan::FinishThenOpen, "another ends the exit first");
        let now = Instant::now();
        let mut book = ExitBook::default();
        assert_eq!(book.next_wake(now), None, "no exit, no wake");
        book.begin(SurfaceId::Start, now + Duration::from_millis(120));
        assert_eq!(book.next_wake(now), Some(Duration::from_millis(120)));
        assert!(book.due(now + Duration::from_millis(60)).is_empty(), "still fading");
        book.begin(SurfaceId::Start, now + Duration::from_millis(200));
        assert_eq!(book.leaving(), [SurfaceId::Start], "a second exit replaces the first");
        assert_eq!(book.due(now + Duration::from_millis(200)), [SurfaceId::Start]);
        assert_eq!((book.next_wake(now), book.leaving().len()), (None, 0), "taken once");
        book.begin(SurfaceId::Start, now + Duration::from_millis(120));
        assert!(book.cancel(SurfaceId::Start) && !book.cancel(SurfaceId::Start), "a reopen cancels it once");
        assert!(book.due(now + Duration::from_secs(1)).is_empty());
    }
}
