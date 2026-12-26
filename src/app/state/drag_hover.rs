//! A file dragged from another app over a window button: once the drag has
//! rested 500 ms on one button, that button's window comes forward without
//! being activated, so the drop lands in it, as Windows' own taskbar does.
//! Over an app's button the window used most lately comes forward, and over
//! a Wide bar's window row, that row's window. Over a button holding several
//! windows, its picker opens instead, never focused; the drag resting 500 ms
//! on a card brings that window forward, and leaving both the button and the
//! picker for 300 ms closes it. A hive's button, the overflow tile and the
//! bar's empty space do nothing, and a drop on the bar or the picker does
//! nothing either. The raise goes to the arranger, checked against the
//! window the model knows.

// Submodules.
#[cfg(test)]
mod drag_hover_tests;
mod drag_picker;

// -- Crate Imports --
use super::AppState;
use super::hive_state::hive_key;
use super::timers::{DRAG_DWELL, DRAG_DWELL_TIMER};
use crate::app::arranger_jobs::ArrangeJob;
use crate::platform::{DragHover, PhysicalPoint, ScreenRectangle, take_drag_hover};
use crate::ui::WindowButtonHit;

/// Where a drag rests: a slot's button, or on the Wide bar one of its
/// window rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DwellSpot {
    pub(super) slot: u64,
    /// The window of the row, by handle bits.
    pub(super) window: Option<isize>,
}

/// What the wait does when a drag that rested in one place is now in
/// another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DwellChange {
    /// The same place: the wait runs on.
    Same,
    /// A new button: the wait starts over.
    Restart,
    /// Off every button: no wait.
    Stop,
}

impl AppState {
    /// A drag moved over a bar, left it or was dropped.
    pub(super) fn on_drag_hovered(&mut self) {
        self.follow_drag_on_notch();
        let Some(hover) = take_drag_hover() else {
            return;
        };
        let over = match &hover {
            DragHover::Over { bar, .. } => Some(*bar),
            DragHover::Ended => None,
        };
        self.follow_drag_on_pop(over);
        let DragHover::Over { bar, point } = hover else {
            self.windows.drag_dwell = None;
            self.host.handle().stop_timer(DRAG_DWELL_TIMER);
            self.leave_drag_picker();
            return;
        };
        let over = match self.drag_picker() {
            Some(rest) if bar == self.flyout.handle => self.card_under(point).map(|window| {
                let spot = DwellSpot {
                    slot: rest.1,
                    window: Some(window),
                };
                (rest.0, spot)
            }),
            _ => {
                let spot = self.bar_for(bar).and_then(|instance| {
                    button_under(point, instance.handle.screen_bounds(), |relative| {
                        instance
                            .bar
                            .window_button_at(instance.surface.to_bar_local(relative))
                    })
                });
                spot.map(|spot| (bar, spot))
            }
        };
        let rested = self.drag_picker();
        let on_picker = bar == self.flyout.handle
            || over.is_some_and(|(on, spot)| Some((on, spot.slot)) == rested);
        if rested.is_some() && on_picker {
            self.flyout.preview.drag_left = false;
        } else if rested.is_some() {
            self.leave_drag_picker();
            return;
        }
        let change = dwell_change(&self.windows.drag_dwell, &over);
        if change == DwellChange::Same {
            return;
        }
        self.windows.drag_dwell = over;
        let host = self.host.handle();
        host.stop_timer(DRAG_DWELL_TIMER);
        if change == DwellChange::Restart {
            let _ = host.start_interval_timer(DRAG_DWELL_TIMER, DRAG_DWELL);
        }
    }

    /// The drag rested long enough: its button's window comes forward, or
    /// a group's picker opens; or it stayed off the picker, which closes.
    pub(super) fn on_drag_dwell_timer(&mut self) {
        self.host.handle().stop_timer(DRAG_DWELL_TIMER);
        if self.drag_picker().is_some() && self.flyout.preview.drag_left {
            self.close_flyout(false);
            return;
        }
        let Some((bar, spot)) = self.windows.drag_dwell else {
            return;
        };
        let key = spot.slot;
        let is_hive = self
            .settings
            .session
            .store()
            .hives()
            .iter()
            .any(|hive| hive_key(&hive.id) == key);
        let Some(slot) = self.slot_on(bar, key) else {
            return;
        };
        if !is_hive && spot.window.is_none() && slot.windows.len() > 1 {
            if self.drag_picker() == Some((bar, key)) {
                return;
            }
            self.open_drag_picker(bar, key);
            return;
        }
        let entries = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| (entry.window(), entry.bits(), entry.last_active));
        let window = dwell_window(is_hive, spot.window, entries);
        if let Some(window) = window.filter(|window| window.is_alive()) {
            self.send_arrangement(window, ArrangeJob::Raise);
        }
    }
}

/// Where a drag at `point`, in screen pixels, rests over a bar whose window
/// spans `bounds`. `button_at` finds what lies under a point relative to the
/// bar's window; a slot's button and a Wide bar's window row count.
pub(super) fn button_under(
    point: PhysicalPoint,
    bounds: ScreenRectangle,
    button_at: impl FnOnce(PhysicalPoint) -> Option<WindowButtonHit>,
) -> Option<DwellSpot> {
    let relative = PhysicalPoint {
        x: point.x - bounds.left,
        y: point.y - bounds.top,
    };
    match button_at(relative) {
        Some(WindowButtonHit::Slot(slot)) => Some(DwellSpot { slot, window: None }),
        Some(WindowButtonHit::Child { slot, window }) => Some(DwellSpot {
            slot,
            window: Some(window),
        }),
        _ => None,
    }
}

/// What a drag that rested on `resting` and is now on `over` does to the
/// wait.
pub(super) fn dwell_change<Place: PartialEq>(
    resting: &Option<Place>,
    over: &Option<Place>,
) -> DwellChange {
    if over == resting {
        DwellChange::Same
    } else if over.is_some() {
        DwellChange::Restart
    } else {
        DwellChange::Stop
    }
}

/// The window a rested drag brings forward: none for a hive's button; the
/// row's own window for a Wide bar's row (`row`, by handle bits); else the one
/// of `windows` that came forward most lately. Each window is given with its
/// handle bits and when it last came forward.
pub(super) fn dwell_window<Window>(
    is_hive: bool,
    row: Option<isize>,
    windows: impl IntoIterator<Item = (Window, isize, u64)>,
) -> Option<Window> {
    if is_hive {
        return None;
    }
    let mut windows = windows.into_iter();
    match row {
        Some(bits) => windows
            .find(|(_, window_bits, _)| *window_bits == bits)
            .map(|(window, ..)| window),
        None => windows
            .max_by_key(|(.., last_active)| *last_active)
            .map(|(window, ..)| window),
    }
}
