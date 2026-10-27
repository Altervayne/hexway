//! The moments arranging wakes Start for: a pen or finger held still long
//! enough to enter edit mode, a drag's settle and dwells, the end of a flight
//! home or of a reflow, the footer line and "Saved" note running out, and the
//! pointer's rest on a menu row that opens or closes a cascade; and Start's
//! next wake over all of them, a confirm's or an ask's arming and a tip's.
//! Each is a deadline, never a frame loop: nothing wakes Start at rest.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::confirm::Confirm;
use super::super::drag::PressTarget;
use super::super::{Start, StartAction, StartOutcome, Target};

impl Start {
    /// The next moment Start wants to be woken, if any.
    pub fn deadline(&self) -> Option<Instant> {
        let confirm = self.confirm.as_ref().and_then(Confirm::arms_at);
        let ask = self
            .runs
            .ask
            .as_ref()
            .and_then(|dialog| dialog.arming.as_ref().and_then(|arming| arming.arms_at()));
        [confirm, ask, self.arrange_deadline(), self.tip_deadline()]
            .into_iter()
            .flatten()
            .min()
    }

    /// The moment Start asked for came: what it shows may have armed, a dwell
    /// may have fired.
    pub fn on_deadline(&mut self) -> StartOutcome {
        self.on_deadline_at(Instant::now())
    }

    /// The next moment arranging wants Start woken.
    pub(in crate::ui::start) fn arrange_deadline(&self) -> Option<Instant> {
        let arrange = &self.arrange;
        let hold = arrange
            .press
            .filter(|_| arrange.drag.is_none())
            .and_then(|press| press.hold_deadline());
        let drag = arrange.drag.as_ref().and_then(|drag| drag.next_deadline());
        let flight = arrange.flight.as_ref().map(|flight| flight.until);
        let footer = arrange.footer.as_ref().map(|footer| footer.until);
        [
            hold,
            drag,
            flight,
            footer,
            arrange.saved_until,
            self.motion.reflow_until,
            self.menu_rest_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Wake at `now`: fire what came due.
    pub(in crate::ui::start) fn on_deadline_at(&mut self, now: Instant) -> StartOutcome {
        self.motion.menu_repaint();
        let mut outcome = StartOutcome::redraw(true);
        if let Some(press) = self.arrange.press.as_mut() {
            let held = press.hold_deadline().is_some_and(|at| now >= at);
            if held && self.arrange.drag.is_none() {
                press.held = true;
                let target = press.target;
                self.enter_edit_mode();
                if let PressTarget::Tile(index) = target {
                    self.focus = Some(Target::Tile(index));
                }
            }
        }
        if self.arrange.drag.is_some() {
            self.advance_drag(now);
        }
        if self
            .arrange
            .flight
            .as_ref()
            .is_some_and(|flight| now >= flight.until)
        {
            self.arrange.flight = None;
        }
        if self
            .arrange
            .footer
            .as_ref()
            .is_some_and(|footer| now >= footer.until)
        {
            self.arrange.footer = None;
        }
        if self.arrange.saved_until.is_some_and(|until| now >= until) {
            self.arrange.saved_until = None;
        }
        self.settle_menu_rest(now);
        self.motion.end_reflow_by(now);
        outcome.action = StartAction::None;
        outcome.deadline = self.deadline();
        outcome
    }
}
