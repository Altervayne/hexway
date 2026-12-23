//! The ghost of a bar being moved: drawn in the drag window, the bar's
//! thickness along the whole edge the pointer is nearest of the screen under
//! it, and drawn again only when that place changes. A screen whose bar's
//! edge `config.ini` sets takes no ghost, nor does one with a dock.

// -- Crate Imports --
use super::super::AppState;
use super::move_steps::MoveTarget;
use super::settings_screens::screen_box;
use crate::config::{DockEdge, ScreenBox, nearest_open_edge};
use crate::platform::{ScreenRectangle, cursor_position, windows_taskbar_depths};
use crate::render::DpiScale;
use crate::ui::{band_thickness, draw_bar_ghost};

impl AppState {
    /// Where the bar would land if let go now: the edge nearest the pointer
    /// of the screen under it, among those that can hold a setup, never an
    /// edge leading to another screen. `None` between screens.
    pub(super) fn move_target_under_pointer(&self) -> Option<MoveTarget> {
        let point = cursor_position()?;
        let screens: Vec<ScreenBox> = self.settings.screens.iter().map(screen_box).collect();
        let (screen, _) = self.settings.screens.iter().enumerate().find(|(index, screen)| {
            let bounds = screen.monitor.bounds;
            screen.is_identifiable()
                && !self.keeps_its_bars(*index)
                && !self.edge_locked(&screen.monitor.device_name)
                && point.x >= bounds.left
                && point.x < bounds.right
                && point.y >= bounds.top
                && point.y < bounds.bottom
        })?;
        let edge = nearest_open_edge(&screens, screen, point.x, point.y)?;
        Some(MoveTarget { screen, edge })
    }

    /// Show the ghost of the bar being moved at `target`.
    pub(super) fn show_bar_ghost(&mut self, target: MoveTarget) {
        let Some(moving) = self.screens.moving.as_ref() else {
            return;
        };
        let Some(screen) = self.settings.screens.get(target.screen) else {
            return;
        };
        let dpi = screen.monitor.dpi;
        let band = band_thickness(target.edge, moving.thickness, moving.width);
        let thickness = DpiScale::from_dots_per_inch(dpi).logical_to_physical(band);
        // A shown Windows taskbar on that edge keeps its place: the bar docks
        // inside it.
        let inset = windows_taskbar_depths(screen.monitor.bounds)
            .into_iter()
            .find(|(edge, depth)| *edge == target.edge && *depth > TASKBAR_SLIVER)
            .map_or(0, |(_, depth)| depth);
        let placement = ghost_placement(screen.monitor.bounds, target.edge, thickness, inset);
        let style = self.settings.effective.look.bar_style;
        let palette = self.settings.palette;
        let shown = self
            .drag_window
            .show_ghost(&self.render_device, placement, dpi, |context| {
                draw_bar_ghost(context, &palette, style)
            });
        if let Err(error) = shown {
            self.note_render_failure("bar ghost failed", &error);
        }
    }
}

/// The deepest an auto-hidden taskbar reaches into its screen, in pixels: a
/// taskbar reaching no further reserves nothing.
const TASKBAR_SLIVER: i32 = 4;

/// Where the ghost of a bar `thickness` pixels thick sits on `edge` of a
/// screen whose bounds are `monitor`, `inset` pixels in from the edge.
fn ghost_placement(
    monitor: ScreenRectangle,
    edge: DockEdge,
    thickness: i32,
    inset: i32,
) -> ScreenRectangle {
    match edge {
        DockEdge::Bottom => ScreenRectangle {
            top: monitor.bottom - inset - thickness,
            bottom: monitor.bottom - inset,
            ..monitor
        },
        DockEdge::Top => ScreenRectangle {
            top: monitor.top + inset,
            bottom: monitor.top + inset + thickness,
            ..monitor
        },
        DockEdge::Left => ScreenRectangle {
            left: monitor.left + inset,
            right: monitor.left + inset + thickness,
            ..monitor
        },
        DockEdge::Right => ScreenRectangle {
            left: monitor.right - inset - thickness,
            right: monitor.right - inset,
            ..monitor
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ghost_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    #[test]
    fn the_ghost_lies_along_the_whole_edge_where_the_bar_would_dock() {
        let monitor = ScreenRectangle {
            left: 1920,
            top: -45,
            right: 3840,
            bottom: 1035,
        };
        let left = ghost_placement(monitor, DockEdge::Left, 48, 0);
        assert_eq!(
            (left.left, left.top, left.right, left.bottom),
            (1920, -45, 1968, 1035)
        );
        let top = ghost_placement(monitor, DockEdge::Top, 48, 0);
        assert_eq!(
            (top.left, top.top, top.right, top.bottom),
            (1920, -45, 3840, 3)
        );
        let bottom = ghost_placement(monitor, DockEdge::Bottom, 48, 48);
        assert_eq!(
            (bottom.top, bottom.bottom),
            (939, 987),
            "above a shown taskbar"
        );
        let right = ghost_placement(monitor, DockEdge::Right, 56, 0);
        assert_eq!(
            (right.left, right.right),
            (3784, 3840),
            "a side edge's own width"
        );
    }
}
