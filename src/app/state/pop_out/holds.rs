//! What keeps a popped-out bar out: Start opened from it, its window list
//! surface, a status panel opened from it, the keyboard on it, a drag on it, a
//! file dragged over it, a change on its screen waiting to be kept, the bar being moved, a
//! screen tool open, and the pointer on it. When the last of those goes, the
//! linger before it hides starts. A dock whose place is free stays out for as
//! long. Also the timers a popped-out bar runs on its own window.

// -- Crate Imports --
use super::super::AppState;
use super::{HIDE_TIMER, REST_TIMER, SLID_TIMER};
use crate::platform::{ScreenRectangle, TimerId, WindowHandle, cursor_position};

impl AppState {
    /// Whether something opened from the bar at `index` keeps it out.
    pub(in crate::app::state) fn pop_held(&self, index: usize) -> bool {
        let handle = self.bars[index].handle;
        (self.start.visible && self.start.opened_from == Some(handle))
            || (self.flyout.visible
                && self.flyout.opened_for.is_some_and(|(bar, _)| bar == handle))
            || self.status_open_on(handle)
            || self.key_stop_on(handle)
            || self.bars[index].bar.is_dragging()
            || self.bars[index]
                .pop
                .as_ref()
                .is_some_and(|pop| pop.dragged_over || pop.dock.as_ref().is_some_and(|dock| dock.is_free()))
            || self.screen_tool.holds_bars()
            || self
                .screens
                .holds_bar(handle, &self.bars[index].monitor_device_name)
    }

    /// Whether the pointer is on a part of the bar at `index` that takes
    /// it: between islands is off the bar.
    pub(super) fn pointer_on_bar(&self, index: usize) -> bool {
        let instance = &self.bars[index];
        let bounds = instance.handle.screen_bounds();
        let whole = [ScreenRectangle {
            left: 0,
            top: 0,
            right: bounds.width(),
            bottom: bounds.height(),
        }];
        let parts = instance
            .pop
            .as_ref()
            .and_then(|pop| pop.region.as_deref())
            .unwrap_or(&whole);
        cursor_position().is_some_and(|point| {
            let (x, y) = (point.x - bounds.left, point.y - bounds.top);
            parts
                .iter()
                .any(|part| x >= part.left && x < part.right && y >= part.top && y < part.bottom)
        })
    }

    /// Something that held popped-out bars out went: each one the pointer
    /// is not on starts its linger.
    pub(in crate::app::state) fn release_pop_holds(&mut self) {
        for index in 0..self.bars.len() {
            let free = self.bars[index].pop.as_ref().is_some_and(|pop| pop.shown);
            if free && !self.pop_held(index) && !self.pointer_on_bar(index) {
                self.arm_pop_hide(index);
            } else {
                self.resettle_dock(index);
            }
        }
    }

    /// A timer of a popped-out bar fired on `window`. Returns whether it was
    /// one.
    pub(in crate::app::state) fn on_pop_timer(
        &mut self,
        window: WindowHandle,
        timer: TimerId,
    ) -> bool {
        let Some(index) = self.bars.iter().position(|bar| bar.handle == window) else {
            return false;
        };
        match timer {
            REST_TIMER => self.on_rest_due(index),
            HIDE_TIMER => self.on_hide_due(index),
            SLID_TIMER => self.on_slid(index),
            _ => return self.on_dock_timer(index, timer),
        }
        true
    }
}
