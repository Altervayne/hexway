//! The arranger's side of a hive switch and of a put back: each step on one
//! window, run only while its switch is still the live one, so a switch the
//! person cancelled (by choosing another window, by a display change, or by
//! starting another switch) stops between any two calls. Serving takes the
//! placement call as a parameter, as the arranger's other jobs do.

// -- Std Imports --
use std::sync::atomic::{AtomicU64, Ordering};

// -- Crate Imports --
use super::lift::lift_quietly;
use crate::platform::{
    ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, QuietOutcome, SavedPlacement,
    maximize_in_front, minimize_quietly, restore_quietly, stack_behind,
};

/// One step on one window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum HiveStep {
    /// Come back from minimized, without activation.
    Restore,
    Place(PlaceTarget),
    /// Stack directly behind this window, or lift to the top of the
    /// windows that do not stay on top.
    StackBehind(Option<ForeignWindow>),
    Minimize,
    /// Maximized again on the screen `screen`: truly, with its own record,
    /// when it is in front; filling the work area when it is not.
    Maximize {
        screen: String,
        placement: Option<SavedPlacement>,
    },
}

/// What a step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum HiveStepOutcome {
    Quiet(QuietOutcome),
    Placed(PlaceOutcome),
    /// Its switch was no longer the live one: nothing was done.
    Cancelled,
}

impl HiveStepOutcome {
    /// The window refused Hexway: it runs as administrator.
    pub(in crate::app) fn refused(self) -> bool {
        matches!(
            self,
            HiveStepOutcome::Quiet(QuietOutcome::Refused)
                | HiveStepOutcome::Placed(PlaceOutcome::Refused)
        )
    }

    /// The window was gone.
    pub(in crate::app) fn gone(self) -> bool {
        matches!(
            self,
            HiveStepOutcome::Quiet(QuietOutcome::Gone)
                | HiveStepOutcome::Placed(PlaceOutcome::Gone)
        )
    }

    /// The window was not responding, so nothing was sent.
    pub(in crate::app) fn hung(self) -> bool {
        matches!(
            self,
            HiveStepOutcome::Quiet(QuietOutcome::Hung)
                | HiveStepOutcome::Placed(PlaceOutcome::Hung)
        )
    }
}

/// Run `step` on `window` while `switch` is what `live` holds.
pub(in crate::app) fn serve_hive_step(
    window: ForeignWindow,
    step: &HiveStep,
    switch: u64,
    live: &AtomicU64,
    place: &impl Fn(ForeignWindow, &PlaceTarget) -> PlaceOutcome,
) -> HiveStepOutcome {
    if live.load(Ordering::SeqCst) != switch {
        return HiveStepOutcome::Cancelled;
    }
    match step {
        HiveStep::Restore => HiveStepOutcome::Quiet(restore_quietly(window)),
        HiveStep::Place(target) => HiveStepOutcome::Placed(place(window, target)),
        HiveStep::StackBehind(Some(after)) => HiveStepOutcome::Quiet(stack_behind(window, *after)),
        HiveStep::StackBehind(None) => HiveStepOutcome::Quiet(lift_quietly(window)),
        HiveStep::Minimize => HiveStepOutcome::Quiet(minimize_quietly(window)),
        HiveStep::Maximize { screen, placement } => {
            let in_front = placement
                .as_ref()
                .and_then(|placement| maximize_in_front(window, placement, false));
            match in_front {
                Some(outcome) => HiveStepOutcome::Quiet(outcome),
                None => HiveStepOutcome::Placed(place(
                    window,
                    &PlaceTarget {
                        screen: screen.clone(),
                        frame: PlaceFrame::Kept,
                        state: PlaceState::Maximized,
                    },
                )),
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HiveStep, HiveStepOutcome, serve_hive_step};
    use crate::platform::{
        ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, ScreenRectangle,
    };
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn a_step_of_a_cancelled_switch_does_nothing_at_all() {
        let live = AtomicU64::new(4);
        let calls = Cell::new(0);
        let place = |_: ForeignWindow, _: &PlaceTarget| {
            calls.set(calls.get() + 1);
            PlaceOutcome::Placed(ScreenRectangle {
                left: 0,
                top: 0,
                right: 10,
                bottom: 10,
            })
        };
        let step = HiveStep::Place(PlaceTarget {
            screen: "\\\\.\\DISPLAY1".to_owned(),
            frame: PlaceFrame::Fractions([0, 0, 5000, 10000]),
            state: PlaceState::Normal,
        });
        let window = ForeignWindow::for_test(10, 4);
        assert!(matches!(
            serve_hive_step(window, &step, 4, &live, &place),
            HiveStepOutcome::Placed(_)
        ));
        live.store(5, Ordering::SeqCst);
        assert_eq!(
            serve_hive_step(window, &step, 4, &live, &place),
            HiveStepOutcome::Cancelled
        );
        assert_eq!(
            calls.get(),
            1,
            "the cancelled step never reached the window"
        );
    }
}
