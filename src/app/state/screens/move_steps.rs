//! Move bar's steps, pure: a bar waits to be picked up, a press on it picks
//! it up, a move shows the ghost where it would land, and the release puts it
//! there, unless that is where it was. What the drag holds (plain Esc,
//! registered) is taken at the pickup and let go the moment the mode ends,
//! however it ends. Esc, Cancel, another button, the pointer's capture lost,
//! the displays changing or the bar gone end the mode with nothing changed;
//! so does the wait running out before the bar is picked up.

// -- Crate Imports --
use crate::config::DockEdge;

/// Where a bar would land: a connected screen, by its place, and an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MoveTarget {
    pub(super) screen: usize,
    pub(super) edge: DockEdge,
}

/// What reaches the mode, besides the pickup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MoveInput {
    /// The pointer moved, over the place it would land, if any.
    Moved(Option<MoveTarget>),
    /// The left button came up.
    Released,
    /// A press of another button.
    OtherPress,
    CaptureLost,
    Escape,
    Cancel,
    /// The wait for a pickup ran out.
    TimedOut,
    DisplaysChanged,
    BarGone,
}

/// What the mode asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MoveOutcome {
    Wait,
    ShowGhost(MoveTarget),
    /// Put the bar there; the mode is over.
    Commit(MoveTarget),
    /// The mode is over with nothing changed.
    End,
}

/// One move of a bar, holding `Hold` while it is dragged.
pub(super) struct MoveSession<Hold> {
    origin: MoveTarget,
    carrying: bool,
    ghost: Option<MoveTarget>,
    hold: Option<Hold>,
}

impl<Hold> MoveSession<Hold> {
    /// A bar at `origin` waiting to be picked up.
    pub(super) fn new(origin: MoveTarget) -> MoveSession<Hold> {
        MoveSession {
            origin,
            carrying: false,
            ghost: None,
            hold: None,
        }
    }

    /// Whether the mode holds what the drag took.
    #[cfg(test)]
    pub(super) fn holds(&self) -> bool {
        self.hold.is_some()
    }

    /// Whether the bar is picked up.
    pub(super) fn carrying(&self) -> bool {
        self.carrying
    }

    /// Where the ghost shows now.
    pub(super) fn ghost(&self) -> Option<MoveTarget> {
        self.ghost
    }

    /// A left press on the bar picks it up, holding `hold` for the drag.
    /// Returns whether it was picked up now.
    pub(super) fn pick_up(&mut self, hold: Option<Hold>) -> bool {
        if self.carrying {
            return false;
        }
        self.carrying = true;
        self.hold = hold;
        true
    }

    /// Take `input`; an ending lets go of the hold.
    pub(super) fn step(&mut self, input: MoveInput) -> MoveOutcome {
        let outcome = match input {
            MoveInput::Moved(Some(target)) if self.carrying && self.ghost != Some(target) => {
                self.ghost = Some(target);
                MoveOutcome::ShowGhost(target)
            }
            MoveInput::Moved(_) => MoveOutcome::Wait,
            MoveInput::Released if self.carrying => match self.ghost {
                Some(target) if target != self.origin => MoveOutcome::Commit(target),
                _ => MoveOutcome::End,
            },
            MoveInput::Released => MoveOutcome::Wait,
            MoveInput::TimedOut if self.carrying => MoveOutcome::Wait,
            MoveInput::OtherPress
            | MoveInput::CaptureLost
            | MoveInput::Escape
            | MoveInput::Cancel
            | MoveInput::TimedOut
            | MoveInput::DisplaysChanged
            | MoveInput::BarGone => MoveOutcome::End,
        };
        if matches!(outcome, MoveOutcome::Commit(_) | MoveOutcome::End) {
            self.hold = None;
        }
        outcome
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MoveInput, MoveOutcome, MoveSession, MoveTarget};
    use crate::config::DockEdge;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Counts how often it was let go.
    struct Held(Rc<Cell<u32>>);

    impl Drop for Held {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    const HOME: MoveTarget = MoveTarget {
        screen: 0,
        edge: DockEdge::Bottom,
    };
    const TOP: MoveTarget = MoveTarget {
        screen: 0,
        edge: DockEdge::Top,
    };
    const OTHER: MoveTarget = MoveTarget {
        screen: 1,
        edge: DockEdge::Left,
    };

    /// A move picked up, holding a counter.
    fn picked_up() -> (MoveSession<Held>, Rc<Cell<u32>>) {
        let released = Rc::new(Cell::new(0));
        let mut moving = MoveSession::new(HOME);
        assert!(moving.pick_up(Some(Held(released.clone()))));
        (moving, released)
    }

    #[test]
    fn nothing_is_held_until_the_pickup_and_a_second_press_takes_nothing() {
        let mut moving: MoveSession<Held> = MoveSession::new(HOME);
        assert!(!moving.holds() && !moving.carrying());
        assert_eq!(moving.step(MoveInput::Moved(Some(TOP))), MoveOutcome::Wait);
        let (mut moving, released) = picked_up();
        assert!(moving.holds() && moving.carrying());
        assert!(!moving.pick_up(None), "already carried");
        assert!(moving.holds());
        assert_eq!(released.get(), 0);
    }

    #[test]
    fn a_pickup_move_and_release_puts_the_bar_where_the_ghost_is() {
        let (mut moving, released) = picked_up();
        assert_eq!(
            moving.step(MoveInput::Moved(Some(TOP))),
            MoveOutcome::ShowGhost(TOP)
        );
        assert_eq!(moving.step(MoveInput::Moved(Some(TOP))), MoveOutcome::Wait);
        assert_eq!(moving.step(MoveInput::Moved(None)), MoveOutcome::Wait);
        assert_eq!(
            moving.step(MoveInput::Moved(Some(OTHER))),
            MoveOutcome::ShowGhost(OTHER)
        );
        assert_eq!(moving.ghost(), Some(OTHER));
        assert_eq!(released.get(), 0);
        assert_eq!(moving.step(MoveInput::Released), MoveOutcome::Commit(OTHER));
        assert_eq!(released.get(), 1);
        assert!(!moving.holds());
    }

    #[test]
    fn a_release_where_the_bar_already_is_or_before_any_move_changes_nothing() {
        let (mut moving, released) = picked_up();
        assert_eq!(moving.step(MoveInput::Released), MoveOutcome::End);
        assert_eq!(released.get(), 1);
        let (mut moving, released) = picked_up();
        moving.step(MoveInput::Moved(Some(HOME)));
        assert_eq!(moving.step(MoveInput::Released), MoveOutcome::End);
        assert_eq!(released.get(), 1);
    }

    #[test]
    fn a_release_before_any_pickup_keeps_waiting_and_the_wait_runs_out() {
        let mut moving: MoveSession<Held> = MoveSession::new(HOME);
        assert_eq!(moving.step(MoveInput::Released), MoveOutcome::Wait);
        assert_eq!(moving.step(MoveInput::TimedOut), MoveOutcome::End);
        let (mut moving, released) = picked_up();
        assert_eq!(
            moving.step(MoveInput::TimedOut),
            MoveOutcome::Wait,
            "a drag goes on"
        );
        assert_eq!(released.get(), 0);
    }

    #[test]
    fn every_way_out_ends_with_nothing_changed_and_lets_go_once() {
        for input in [
            MoveInput::Escape,
            MoveInput::Cancel,
            MoveInput::OtherPress,
            MoveInput::CaptureLost,
            MoveInput::DisplaysChanged,
            MoveInput::BarGone,
        ] {
            let mut waiting: MoveSession<Held> = MoveSession::new(HOME);
            assert_eq!(
                waiting.step(input),
                MoveOutcome::End,
                "{input:?} while waiting"
            );
            let (mut moving, released) = picked_up();
            moving.step(MoveInput::Moved(Some(TOP)));
            assert_eq!(moving.step(input), MoveOutcome::End, "{input:?}");
            assert_eq!(released.get(), 1, "{input:?}");
            drop(moving);
            assert_eq!(released.get(), 1, "{input:?} lets go once");
        }
        let (moving, released) = picked_up();
        drop(moving);
        assert_eq!(released.get(), 1, "a move dropped mid drag lets go");
    }
}
