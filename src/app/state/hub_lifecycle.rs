//! Opening and dismissing the command hub, and the item list it is filled from on
//! each open.

// -- Crate Imports --
use super::AppState;
use super::placement::hub_placement;
use crate::config::AppConfig;
use crate::platform::{PhysicalSize, WindowHandle};
use crate::render::LogicalRect;
use crate::ui::{HubItem, QuickAction, WidgetAction};

// #################
// # Hub lifecycle #
// #################

impl AppState {
    /// Open the hub anchored to the Start button of the bar it was clicked on. The
    /// `anchor` is that button's bar-local rectangle; without it there is nothing
    /// to place against. The popup is repositioned, resized, filled from the
    /// current config, shown activated, and given keyboard focus.
    pub(super) fn open_hub(&mut self, bar_window: WindowHandle, anchor: Option<LogicalRect>) {
        let Some(anchor) = anchor else {
            return;
        };
        // Read the owning bar's geometry as plain values, so its borrow ends before
        // the hub is mutated below.
        let Some((dpi, edge, work_area)) = self
            .bars
            .iter()
            .find(|bar_instance| bar_instance.handle == bar_window)
            .map(|bar_instance| (bar_instance.dpi, bar_instance.edge, bar_instance.work_area))
        else {
            return;
        };

        let bar_screen_bounds = bar_window.screen_bounds();
        let placement = hub_placement(anchor, bar_screen_bounds, dpi, edge, work_area);
        let physical_size = PhysicalSize {
            width: placement.width() as u32,
            height: placement.height() as u32,
        };

        // Refill from the current config so an edit to the launcher list shows on
        // the next open without a restart.
        self.hub.hub.set_items(build_hub_items(&self.config));
        self.hub.handle.move_to(placement);
        if let Err(error) = self.hub.surface.resize(physical_size, dpi) {
            eprintln!("hexway: hub surface resize failed: {error}");
        }
        self.hub.dpi = dpi;
        self.hub.window.show_activated();
        self.hub.handle.take_keyboard_focus();
        self.hub.visible = true;
        // Post a paint so the freshly sized, freshly filled hub draws its content.
        self.hub.handle.invalidate_all();
    }

    /// Hide the hub without destroying it — the single dismissal path, reached from
    /// Escape, an activation loss, and a re-click's toggle.
    pub(super) fn hide_hub(&mut self) {
        self.hub.window.hide();
        self.hub.visible = false;
    }
}

// #############
// # Hub items #
// #############

/// Build the hub's item list from config: one item per configured launcher entry
/// (each opening its target), then the built-in quick actions. One flat list, so
/// the hub filters and activates them uniformly.
pub(super) fn build_hub_items(config: &AppConfig) -> Vec<HubItem> {
    let mut items: Vec<HubItem> = config
        .launcher
        .entries
        .iter()
        .map(|entry| HubItem {
            label: entry.label.clone(),
            activation: WidgetAction::LaunchApplication {
                target: entry.target.clone(),
            },
        })
        .collect();

    // The built-in quick actions follow the configured launchers. Labels are
    // interim copy pending a voice pass.
    items.push(HubItem {
        label: "Lock".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::Lock),
    });
    items.push(HubItem {
        label: "Settings".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::OpenSettings),
    });
    items.push(HubItem {
        label: "Hexway Config".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig),
    });
    items
}
