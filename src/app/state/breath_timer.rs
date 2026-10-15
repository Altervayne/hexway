//! The draw that lets a bar's breath go once it is over: after each frame the
//! bar's window arms a one-shot timer for as long as its first breath still
//! has, so a breath never stays past its three cycles, or past its fade when
//! it was cut short.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use crate::platform::{TimerId, WindowHandle};

/// The bar timer the end of a breath fires.
const BREATH_TIMER: TimerId = TimerId(44);

impl BarInstance {
    /// Draw again once the first breath playing is over; no breath, no
    /// timer. A timer that cannot be set leaves a breath at rest, unseen.
    pub(super) fn arm_breath_end(&self) {
        match self.bar.breath_left(Instant::now()) {
            Some(left) => {
                let _ = self.handle.start_interval_timer(BREATH_TIMER, left.max(Duration::from_millis(1)));
            }
            None => self.handle.stop_timer(BREATH_TIMER),
        }
    }
}

impl AppState {
    /// A breath ended on the bar `window`: it draws again without it.
    /// Returns whether `timer` was a breath's.
    pub(super) fn on_breath_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != BREATH_TIMER {
            return false;
        }
        let Some(bar) = self.bar_for(window) else {
            return false;
        };
        bar.handle.stop_timer(BREATH_TIMER);
        bar.handle.invalidate_all();
        true
    }
}
