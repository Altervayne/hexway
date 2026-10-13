//! What a hover card belongs to and stands on: an element of a bar, or a
//! hidden icon's cell on the tray's open face; what is up that holds a card
//! off; where its element is now; and the bar edge, DPI, window and work
//! area it is placed against. A face's card stands off the bar the face
//! opened from.

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::CardBlockers;
use crate::config::DockEdge;
use crate::platform::{ScreenRectangle, WindowHandle};
use crate::render::LogicalRect;
use crate::ui::CardTarget;

/// What a card belongs to: its bar, or the tray's face, and its element.
pub(super) type CardOwner = (WindowHandle, CardTarget);

impl AppState {
    /// What is up that a card may not show over: Start, a menu or the window
    /// list's surface, a status panel, a drag, or a lost render device.
    pub(super) fn card_blockers(&self) -> CardBlockers {
        CardBlockers {
            start: self.start.visible,
            menu: self.flyout.visible,
            panel: self.status_flyout.visible.then(|| self.tray_panel_open()),
            drag: self.bars.iter().any(|instance| instance.bar.is_dragging()) || self.tray_dragging(),
            device_lost: self.render_device_lost,
        }
    }

    /// Whether `owner` is an element of the tray's face.
    pub(super) fn on_face(&self, owner: CardOwner) -> bool {
        owner.0 == self.status_flyout.handle
    }

    /// Where `owner`'s element is now, in its window's DIPs; `None` once the
    /// pointer is off it.
    pub(super) fn card_anchor(&self, (window, target): CardOwner) -> Option<LogicalRect> {
        if self.on_face((window, target)) {
            let (id, rect) = self.tray_face_hovered()?;
            return (CardTarget::TrayIcon(id) == target).then_some(rect);
        }
        let instance = self.bars.iter().find(|instance| instance.handle == window)?;
        instance.bar.hovered_card().filter(|(hovered, _)| *hovered == target).map(|(_, rect)| rect)
    }

    /// What `owner`'s card stands on: its bar's edge, the DPI and the screen
    /// rect of the window its element is in, that screen's work area, and
    /// whether that window is the tray's face.
    pub(super) fn card_ground(&self, owner: CardOwner) -> Option<(DockEdge, u32, ScreenRectangle, ScreenRectangle, bool)> {
        let on_face = self.on_face(owner);
        let bar_window = if on_face { self.status_flyout.opened_for?.0 } else { owner.0 };
        let bar = self.bars.iter().find(|bar| bar.handle == bar_window)?;
        let (window, dpi) = if on_face { (self.status_flyout.handle, self.status_flyout.handle.dpi()) } else { (bar.handle, bar.dpi) };
        let work_area = window.monitor_work_area().unwrap_or(bar.monitor_bounds);
        Some((bar.spec.edge, dpi, window.screen_bounds(), work_area, on_face))
    }
}
