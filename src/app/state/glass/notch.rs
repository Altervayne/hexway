//! The notch on glass: it grows and folds with the composed frames, as the
//! bars and the panels move, and is covered with an opaque frame before its
//! glass goes. The bar over it stands on the same glass and follows it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::bar_steps::{self, Slid, Standing, SteppedBars};

impl AppState {
    /// Have the notch step with the composed frames while it moves on glass.
    pub(in crate::app::state) fn follow_notch_on_glass(&mut self) {
        let notch = Notch(self);
        if notch.count() > 0 {
            bar_steps::follow(&notch, 0, Instant::now());
        }
    }

    pub(super) fn step_notch(&mut self) {
        bar_steps::step_all(&mut Notch(self), Instant::now);
    }

    /// Draw the notch opaque at once, and its bar, when it is drawn on glass
    /// it may not have now or has lost.
    pub(super) fn cover_lost_notch(&mut self) {
        let may = self.notch_may_have_glass();
        if self.shelf.notch.as_ref().is_some_and(|notch| notch.glass.is_drawn_on() && !(may && notch.surface.has_glass())) {
            self.draw_notch_now();
        }
    }
}

/// The notch as its steps move it, or none.
struct Notch<'a>(&'a mut AppState);

impl SteppedBars for Notch<'_> {
    fn count(&self) -> usize {
        usize::from(self.0.shelf.notch.is_some())
    }

    fn standing(&self, _index: usize, now: Instant) -> Standing {
        let Some(notch) = &self.0.shelf.notch else {
            return Standing::default();
        };
        Standing {
            glass: notch.surface.has_glass() && self.0.notch_may_have_glass(),
            hidden: false,
            slides: false,
            lags: notch.glass.lags(now) || notch.notch.moves(),
            waits: notch.glass.waits(),
            due: true,
            failing: bar_steps::is_failing(notch.glass.failed, now),
        }
    }

    /// Its window never moves; what hangs in it does.
    fn slide(&mut self, _index: usize, _now: Instant) -> Slid {
        Slid::Set
    }

    fn owe_frame(&mut self, _index: usize) {
        if let Some(notch) = &mut self.0.shelf.notch {
            notch.glass.owed = true;
        }
    }

    fn draw_frame(&mut self, _index: usize) {
        self.0.draw_notch_now();
    }

    fn beat_until(&self, end: Instant) {
        self.0.glass.beat_until(end);
    }
}
