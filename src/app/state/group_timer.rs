//! The draws a centred bar's group asks for: after each frame the bar's window
//! arms a one-shot timer for when its glide ends, or on a dock the startup
//! reveal, so the bar comes to rest without anything polling.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use crate::platform::{TimerId, WindowHandle};

/// The bar timer the group's glide fires.
const GROUP_TIMER: TimerId = TimerId(46);

impl BarInstance {
    /// Draw again when what runs along the bar ends; nothing, no timer. A timer
    /// that cannot be set leaves the rest to the next event that draws the
    /// bar.
    pub(super) fn arm_group_timer(&self) {
        match self.bar.rest_left(Instant::now()) {
            Some(left) => {
                let _ = self.handle.start_interval_timer(GROUP_TIMER, left.max(Duration::from_millis(1)));
            }
            None => self.handle.stop_timer(GROUP_TIMER),
        }
    }
}

impl AppState {
    /// The group's glide ended on the bar `window`: the bar draws again.
    /// Returns whether `timer` was the group's.
    pub(super) fn on_group_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != GROUP_TIMER {
            return false;
        }
        let Some(bar) = self.bar_for(window) else {
            return false;
        };
        bar.handle.stop_timer(GROUP_TIMER);
        bar.handle.invalidate_all();
        true
    }
}
