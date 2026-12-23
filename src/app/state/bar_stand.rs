//! What surfaces opened from a bar stand off, in screen pixels: the bar's
//! window, or for a dock its plate, which begins below the window's top. The
//! work area ends at the window, so for a dock it is given down to the plate,
//! else a surface would be held off it.

// -- Crate Imports --
use super::bar_instance::BarInstance;
use crate::platform::ScreenRectangle;
use crate::render::DpiScale;

/// A bar's outline and the work area beside it, for placing a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarStand {
    pub(super) bounds: ScreenRectangle,
    pub(super) work_area: ScreenRectangle,
}

/// The stand of a bar window at `bounds` whose ground begins `inset` pixels
/// under its top; a bar filling its window has none and keeps both.
pub(super) fn stand_on(bounds: ScreenRectangle, work_area: ScreenRectangle, inset: i32) -> BarStand {
    let top = bounds.top + inset;
    let bottom = if inset > 0 && work_area.bottom == bounds.top { top } else { work_area.bottom };
    BarStand { bounds: ScreenRectangle { top, ..bounds }, work_area: ScreenRectangle { bottom, ..work_area } }
}

impl BarInstance {
    /// What a surface opened from this bar stands off, from its last frame.
    pub(super) fn stand(&self) -> BarStand {
        let work_area = self.handle.monitor_work_area().unwrap_or(self.monitor_bounds);
        let inset = DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(self.bar.ground_inset());
        stand_on(self.handle.screen_bounds(), work_area, inset)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarStand, stand_on};
    use crate::app::state::chip_place::chip_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    const fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    #[test]
    fn a_bar_filling_its_window_stands_where_it_is() {
        let (bounds, work_area) = (rectangle(0, 1032, 1920, 1080), rectangle(0, 0, 1920, 1032));
        assert_eq!(stand_on(bounds, work_area, 0), BarStand { bounds, work_area });
    }

    #[test]
    fn a_surface_stands_on_the_dock_s_plate_and_not_on_its_window() {
        let (bounds, work_area) = (rectangle(0, 992, 1920, 1080), rectangle(0, 32, 1920, 992));
        let stand = stand_on(bounds, work_area, 9);
        assert_eq!((stand.bounds.top, stand.work_area.bottom), (1001, 1001));
        let placed = chip_placement(DockEdge::Bottom, stand.bounds, (960, 1030), stand.work_area, (300, 200));
        assert_eq!(placed.bottom, 1001, "its own margin holds it off the plate");
        let hidden = rectangle(0, 32, 1920, 1080);
        assert_eq!(stand_on(bounds, hidden, 9).work_area, hidden, "a bar that reserves nothing");
    }
}
