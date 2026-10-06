//! Opening and dismissing the command hub, and the item list it is filled from on
//! each open.

// -- Crate Imports --
use super::AppState;
use super::placement::hub_placement;
use crate::config::{BarForm, BarStyle, DockEdge, EffectiveSettings, LookKey, LookPreset};
use crate::platform::{PhysicalSize, ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{HubAnchor, HubItem, HubSeam, QuickAction, WidgetAction};

// #################
// # Hub lifecycle #
// #################

impl AppState {
    /// Open the hub anchored to the Start button of the bar it was clicked on. The
    /// `anchor` is where that button asks the hub to open from; without it there
    /// is nothing to place against. The popup is repositioned, resized, filled
    /// from the current settings, drawn, and only then shown activated and given
    /// keyboard focus, so its first frame on screen is this open's list. The
    /// button then shows the hub as open.
    pub(super) fn open_hub(&mut self, bar_window: WindowHandle, anchor: Option<HubAnchor>) {
        let Some(anchor) = anchor else {
            return;
        };
        // A lost device cannot draw the hub, and an undrawn hub shows nothing.
        if self.render_device_lost {
            return;
        }
        // Read the owning bar's geometry as plain values, so its borrow ends before
        // the hub is mutated below.
        let Some((dpi, edge, monitor_bounds, device_name)) = self
            .bars
            .iter()
            .find(|bar_instance| bar_instance.handle == bar_window)
            .map(|bar_instance| {
                (
                    bar_instance.dpi,
                    bar_instance.spec.edge,
                    bar_instance.monitor_bounds,
                    bar_instance.monitor_device_name.clone(),
                )
            })
        else {
            return;
        };
        let work_area = bar_window.monitor_work_area().unwrap_or(monitor_bounds);

        let bar_screen_bounds = bar_window.screen_bounds();
        let placement = hub_placement(anchor.rect, bar_screen_bounds, dpi, edge, work_area);
        let seam = anchor.seam_center.map(|center| HubSeam {
            edge,
            center: seam_center_on_hub(center, bar_screen_bounds, placement, dpi, edge),
        });
        let physical_size = PhysicalSize {
            width: placement.width() as u32,
            height: placement.height() as u32,
        };

        // Refill from the settings on each open, so the list always reflects the
        // model `AppState` holds.
        self.hub
            .hub
            .set_items(build_hub_items(&self.settings.effective, Some(&device_name)));
        self.hub.hub.set_seam(seam);
        self.hub.handle.move_to(placement);
        if let Err(error) = self.hub.surface.resize(physical_size, dpi) {
            self.note_render_failure("hub surface resize failed", &error);
        }
        self.hub.dpi = dpi;
        let drawn = self.hub.draw(&self.render_device, &self.settings.palette);
        if let Err(error) = drawn {
            self.note_render_failure("hub draw failed", &error);
            return;
        }
        self.hub.window.show_activated();
        self.hub.handle.take_keyboard_focus();
        self.hub.visible = true;
        self.hub.opened_from = Some(bar_window);
        self.mark_hub_open_on(bar_window, true);
    }

    /// Hide the hub without destroying it: the single dismissal path, reached from
    /// Escape, an activation loss, a press on a bar, and a re-click's toggle.
    pub(super) fn hide_hub(&mut self) {
        self.hub.window.hide();
        self.hub.visible = false;
        if let Some(bar_window) = self.hub.opened_from.take() {
            self.mark_hub_open_on(bar_window, false);
        }
    }

    /// Show on a bar's Start button whether its hub is open, repainting the bar
    /// only when that changes.
    fn mark_hub_open_on(&mut self, bar_window: WindowHandle, open: bool) {
        if let Some(bar_instance) = self.bar_for(bar_window) {
            if bar_instance.bar.set_hub_open(open) {
                bar_instance.handle.invalidate_all();
            }
        }
    }
}

/// Where along the hub's bar-facing edge the mark's centre falls, in hub-local
/// DIPs: the bar-local centre taken to the screen, then into the hub.
fn seam_center_on_hub(
    center: LogicalPoint,
    bar_screen_bounds: ScreenRectangle,
    hub_placement: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
) -> f32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let physical = if edge.is_horizontal() {
        bar_screen_bounds.left + scale.logical_to_physical(center.x) - hub_placement.left
    } else {
        bar_screen_bounds.top + scale.logical_to_physical(center.y) - hub_placement.top
    };
    scale.physical_to_logical(physical)
}

// #############
// # Hub items #
// #############

/// Build the hub's item list from the settings: one item per configured
/// launcher entry (each opening its target), the built-in quick actions, then
/// the look rows. One flat list, so the hub filters and activates them
/// uniformly. A look row whose key `config.ini` locks is left out: the value it
/// would save could never show. With `screen`, the screen the hub opens from, a
/// key that screen's monitor section sets locks its row too.
pub(super) fn build_hub_items(settings: &EffectiveSettings, screen: Option<&str>) -> Vec<HubItem> {
    let is_locked = |key: LookKey| match screen {
        Some(device_name) => settings.is_locked_on_screen(key, device_name),
        None => settings.is_locked(key),
    };
    let mut items: Vec<HubItem> = settings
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

    let quick_action = |label: &str, action: QuickAction| HubItem {
        label: label.to_owned(),
        activation: WidgetAction::RunQuickAction(action),
    };
    items.push(quick_action("Lock", QuickAction::Lock));
    items.push(quick_action("Settings", QuickAction::OpenSettings));
    items.push(quick_action("Hexway Config", QuickAction::OpenHexwayConfig));

    // The look rows: each saves one look choice to settings.ini.
    if !is_locked(LookKey::Preset) {
        for preset in LookPreset::ALL {
            let label = format!("Look: {}", preset_label(preset));
            items.push(quick_action(&label, QuickAction::ApplyPreset(preset)));
        }
    }
    if !is_locked(LookKey::Form) {
        let (label, form) = match settings.look.form {
            BarForm::Docked => ("Form: Islands", BarForm::Islands),
            BarForm::Islands => ("Form: Docked", BarForm::Docked),
        };
        items.push(quick_action(label, QuickAction::SetBarForm(form)));
    }
    if !is_locked(LookKey::BarStyle) {
        let (label, style) = match settings.look.bar_style {
            BarStyle::Premium => ("Style: Console", BarStyle::Console),
            BarStyle::Console => ("Style: Premium", BarStyle::Premium),
        };
        items.push(quick_action(label, QuickAction::SetBarStyle(style)));
    }
    items
}

/// A preset's name as a row shows it.
fn preset_label(preset: LookPreset) -> &'static str {
    match preset {
        LookPreset::Corridor => "Corridor",
        LookPreset::Bridge => "Bridge",
        LookPreset::Dock => "Dock",
        LookPreset::NightShift => "Night shift",
        LookPreset::DeepSpace => "Deep space",
        LookPreset::Mono => "Mono",
    }
}
