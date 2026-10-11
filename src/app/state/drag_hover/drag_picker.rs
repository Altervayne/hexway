//! A group button's picker opened by a file drag's rest: its cards, never
//! focused, taking the drag too, so a rest on a card can bring that window
//! forward; it closes once the drag has stayed off both the button and the
//! picker for a while.

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::DRAG_DWELL_TIMER;
use crate::platform::{DropTargetRegistration, PhysicalPoint, WindowHandle};
use crate::ui::{FlyoutRow, WindowButtonHit, WindowFlyout};

/// How long a drag may stay off a group's picker before it closes.
const PICKER_LEFT: std::time::Duration = std::time::Duration::from_millis(300);

impl AppState {
    /// The bar and button a drag's rest opened the picker for, while it is
    /// up.
    pub(super) fn drag_picker(&self) -> Option<(WindowHandle, u64)> {
        let rest = self.flyout.preview.drag_rest?;
        let up = self.flyout.visible && self.flyout.opened_for == Some((rest.0, WindowButtonHit::Slot(rest.1)));
        up.then_some(rest)
    }

    /// Open the picker of the group button `key` on `bar` for a drag: its
    /// cards, never focused, taking the drag too.
    pub(super) fn open_drag_picker(&mut self, bar: WindowHandle, key: u64) {
        let Some(slot) = self.slot_on(bar, key) else {
            return;
        };
        let rows: Vec<FlyoutRow> = self
            .picker_rows(bar, &slot)
            .into_iter()
            .filter(|row| matches!(row, FlyoutRow::Window { .. }))
            .collect();
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::preview(rows, style, None, self.card_layout(bar), self.catalog());
        self.show_passive_flyout(bar, key, flyout, false);
        if self.flyout.preview.drop_target.is_none() {
            self.flyout.preview.drop_target = DropTargetRegistration::register(self.flyout.handle);
        }
        self.flyout.preview.drag_rest = Some((bar, key));
        self.flyout.preview.drag_left = false;
    }

    /// The window whose card lies under the drag at `point`, by handle bits.
    pub(super) fn card_under(&self, point: PhysicalPoint) -> Option<isize> {
        let bounds = self.flyout.handle.screen_bounds();
        let relative = PhysicalPoint {
            x: point.x - bounds.left,
            y: point.y - bounds.top,
        };
        let local = self.flyout.surface.to_bar_local(relative);
        self.flyout.flyout.as_ref()?.window_at(local).map(|id| id as isize)
    }

    /// The drag left the group's button and its picker: the picker closes
    /// when the wait ends, unless the drag comes back.
    pub(super) fn leave_drag_picker(&mut self) {
        if self.drag_picker().is_none() || self.flyout.preview.drag_left {
            return;
        }
        self.flyout.preview.drag_left = true;
        self.windows.drag_dwell = None;
        let _ = self.host.handle().start_interval_timer(DRAG_DWELL_TIMER, PICKER_LEFT);
    }
}
