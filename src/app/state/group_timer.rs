//! The application's side of a centred bar's group: what holds it from
//! outside the bar (a menu, the picker, a preview or a hive's card opened from
//! it, and a file dragged over it), and the draws it asks for: after each
//! frame the bar's window arms a one-shot timer for when its waiting change is
//! due or its glide ends, whichever comes first, so a change lands and a glide
//! comes to rest without anything polling.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use crate::platform::{TimerId, WindowHandle};

/// The bar timer the group's settle and glide fire.
const GROUP_TIMER: TimerId = TimerId(46);

impl BarInstance {
    /// Draw again when the group's change is due or its glide ends; neither,
    /// no timer. A timer that cannot be set leaves the change to the next
    /// event that draws the bar.
    pub(super) fn arm_group_timer(&self) {
        let now = Instant::now();
        let left = [self.bar.settle_left(now), self.bar.glide_left(now)].into_iter().flatten().min();
        match left {
            Some(left) => {
                let _ = self.handle.start_interval_timer(GROUP_TIMER, left.max(Duration::from_millis(1)));
            }
            None => self.handle.stop_timer(GROUP_TIMER),
        }
    }
}

impl AppState {
    /// The group's change came due, or its glide ended, on the bar `window`:
    /// the change lands and the bar draws again. Returns whether `timer` was
    /// the group's.
    pub(super) fn on_group_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != GROUP_TIMER {
            return false;
        }
        let Some(bar) = self.bar_for(window) else {
            return false;
        };
        bar.handle.stop_timer(GROUP_TIMER);
        bar.bar.land_settled(Instant::now());
        bar.handle.invalidate_all();
        true
    }

    /// Tell each bar whether a menu, the picker, a preview or a hive's card
    /// opened from it holds its group.
    pub(super) fn hold_groups(&mut self) {
        let opened_from = self.flyout.opened_for.filter(|_| self.flyout.visible).map(|(bar, _)| bar);
        for bar in &mut self.bars {
            if bar.bar.hold_group(opened_from == Some(bar.handle)) {
                bar.handle.invalidate_all();
            }
        }
    }

    /// A file dragged from another app is over the bar `over`, or over none:
    /// it holds that bar's group.
    pub(super) fn hold_groups_for_file(&mut self, over: Option<WindowHandle>) {
        for bar in &mut self.bars {
            if bar.bar.set_file_over(over == Some(bar.handle)) {
                bar.handle.invalidate_all();
            }
        }
    }
}
