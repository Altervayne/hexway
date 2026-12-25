//! A preview held as the picker: the same window, the same cards and the
//! same thumbnails, now taking the focus where it stands, so its keys arrive
//! and a click away closes it. Held mid-rise, it comes to rest at once and
//! its thumbnails show, or as soon as glass made with it is there. How cards stand follows the bar they come from.

// -- Crate Imports --
use super::AppState;
use super::glass::swap_in;
use crate::config::DockEdge;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::render::MotionScale;
use crate::ui::CardLayout;

impl AppState {
    /// Hold the preview of `key` on `bar` as the picker, taking the focus in
    /// place; `return_to` gets it back when the picker closes choosing
    /// nothing. Returns false when no such preview is up.
    pub(super) fn hold_preview(
        &mut self,
        bar: WindowHandle,
        key: u64,
        return_to: Option<ForeignWindow>,
    ) -> bool {
        if self.preview_showing() != Some((bar, key)) {
            return false;
        }
        let rising = self.flyout.preview.motion.is_rising();
        self.end_preview_motion();
        self.flyout.preview.refused.clear();
        if rising {
            let (presence, motion) = swap_in(&self.flyout.surface, MotionScale::Off);
            let _ = self.flyout.surface.set_presence(presence, motion);
            self.hold_thumbnails(presence);
        }
        if let Some(flyout) = &mut self.flyout.flyout {
            flyout.hold();
        }
        self.flyout.return_to = return_to;
        self.flyout.handle.set_activatable(true);
        self.flyout.window.show_activated();
        self.flyout.handle.take_keyboard_focus();
        if !self.flyout.handle.is_foreground() {
            self.close_flyout(false);
            eprintln!("hexway: the window list could not take the focus, so it stays closed");
            return true;
        }
        self.place_and_draw_flyout();
        self.refresh_window_lists();
        true
    }

    /// How cards stand beside `bar`: in a row beside a horizontal bar, in a
    /// column beside a vertical one, against the panel's side toward it.
    pub(super) fn card_layout(&self, bar: WindowHandle) -> CardLayout {
        match self.bar_edge(bar) {
            Some(DockEdge::Right) => CardLayout::RightColumn,
            Some(edge) if !edge.is_horizontal() => CardLayout::Column,
            _ => CardLayout::Row,
        }
    }

    pub(super) fn bar_edge(&self, bar: WindowHandle) -> Option<DockEdge> {
        self.bars
            .iter()
            .find(|instance| instance.handle == bar)
            .map(|instance| instance.spec.edge)
    }
}
