//! What surfaces opened from a bar stand off, in screen pixels: the bar's
//! band, or for a dock its plate, which begins below the band's top. The work
//! area ends at the band, so for a dock it is given down to the plate,
//! else a surface would be held off it.

// -- Crate Imports --
use super::bar_instance::BarInstance;
use crate::config::BarPart;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect};

/// A bar's outline and the work area beside it, for placing a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarStand {
    pub(super) bounds: ScreenRectangle,
    pub(super) work_area: ScreenRectangle,
}

/// The stand of a bar whose band is `bounds` and whose ground begins `inset`
/// pixels under its top; a bar filling its band has none and keeps both.
pub(super) fn stand_on(bounds: ScreenRectangle, work_area: ScreenRectangle, inset: i32) -> BarStand {
    let top = bounds.top + inset;
    let bottom = if inset > 0 && work_area.bottom == bounds.top { top } else { work_area.bottom };
    BarStand { bounds: ScreenRectangle { top, ..bounds }, work_area: ScreenRectangle { bottom, ..work_area } }
}

/// How far under the top of its `band` a bar's ground begins, `ground` pixels
/// under the top of its `window`; never above the band, nor before the first
/// frame, whose ground is at zero.
fn inset_in_band(window: ScreenRectangle, band: ScreenRectangle, ground: i32) -> i32 {
    (window.top + ground - band.top).max(0)
}

impl BarInstance {
    /// What a surface opened from this bar stands off, from its last frame.
    pub(super) fn stand(&self) -> BarStand {
        let work_area = self.handle.monitor_work_area().unwrap_or(self.monitor_bounds);
        let (window, band) = (self.handle.screen_bounds(), self.band());
        let ground = DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(self.bar.ground_inset());
        stand_on(band, work_area, inset_in_band(window, band, ground))
    }

    /// The stand of a surface that opens over `element`, in the bar's DIPs, and
    /// follows it as it shows: a dock's icon grown past the plate holds it off.
    pub(super) fn stand_over(&self, element: LogicalRect) -> BarStand {
        let stand = self.stand();
        if self.spec.part != BarPart::Dock {
            return stand;
        }
        let top = self.handle.screen_bounds().top + DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(element.top);
        BarStand { bounds: ScreenRectangle { top: top.min(stand.bounds.top), ..stand.bounds }, ..stand }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarStand, inset_in_band, stand_on};
    use crate::app::state::chip_place::chip_placement;
    use crate::app::state::placement::start_placement;
    use crate::config::DockEdge;
    use crate::platform::{ScreenRectangle, window_over};
    use crate::render::{DpiScale, LogicalRect, LogicalSize};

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

    #[test]
    fn a_surface_opens_at_the_same_place_whatever_the_window_reaches_past_its_band() {
        // A dock 88 thick, its plate 9 under the band's top, on a second screen
        // at every scale.
        for dpi in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixels = |logical: f32| scale.logical_to_physical(logical);
            let screen = rectangle(-2560, -300, 0, 1140);
            let band = ScreenRectangle { top: screen.bottom - pixels(88.0), ..screen };
            let work_area = ScreenRectangle { top: screen.top + pixels(32.0), bottom: band.top, ..screen };
            let size = LogicalSize { width: 600.0, height: 400.0 };
            let opened = |overhang: f32| {
                let window = window_over(DockEdge::Bottom, band, pixels(overhang));
                let stand = stand_on(band, work_area, inset_in_band(window, band, pixels(overhang + 9.0)));
                // The button's box, in the window's DIPs.
                let button = LogicalRect { left: 300.0, top: overhang + 1.0, right: 356.0, bottom: overhang + 80.0 };
                (stand, start_placement(button, window, (dpi, dpi), DockEdge::Bottom, size, stand.work_area))
            };
            assert_eq!(opened(40.0), opened(0.0), "{dpi}");
            let (stand, start) = opened(40.0);
            let plate = band.top + pixels(9.0);
            assert_eq!((stand.bounds.top, stand.work_area.bottom), (plate, plate), "{dpi}");
            assert_eq!(start.bottom, band.top + pixels(1.0), "{dpi}: off the plate, not off the window");
        }
        let (window, band) = (rectangle(0, 952, 1920, 1080), rectangle(0, 992, 1920, 1080));
        assert_eq!(inset_in_band(window, band, 0), 0, "before the first frame it stands on its band");
        assert_eq!(inset_in_band(band, band, 9), 9, "no overhang");
    }
}
