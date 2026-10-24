//! One open's frame: where Start goes and where its shadow window goes, both
//! from the one work area Start was placed in, so the shadow is never cut to
//! another screen's work area. Start's height is its rows: as many as the
//! main screen's work area holds (from 6 to 12, read again on each display
//! or settings change, never stored). A screen that cannot hold them draws
//! Start at a smaller scale (`start_scale`), and one too small even at 100
//! percent shows the whole rows it holds, so nothing is cut or scrolls; what
//! such a screen cannot show visits a later page. Pure geometry in physical
//! screen pixels.

// -- Crate Imports --
use super::placement::{HEIGHT_ALLOWANCE, centred_start_placement, shadow_placement, start_placement};
use super::start_scale::start_dpi;
use crate::config::{DockEdge, GRID_ROWS};
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
use crate::ui::{rows_within, start_size};

/// The fewest rows the main screen gives Start.
const FEWEST_MAIN_ROWS: u32 = 6;

/// The rows Start shows, from the main screen's work area: as many whole
/// rows as it holds under Start's chrome, from 6 to the grid's 12.
pub(super) fn main_rows(work_area: ScreenRectangle, dpi: u32) -> u32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let available = scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE;
    rows_within(available).clamp(FEWEST_MAIN_ROWS, GRID_ROWS)
}

/// Start's rows on `work_area` with the main screen's `rows`: the whole rows
/// the work area holds when that is fewer, never under one.
fn rows_for(rows: u32, work_area: ScreenRectangle, dpi: u32) -> u32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let available = scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE;
    rows.min(rows_within(available)).max(1)
}

/// Start's rectangle and its shadow's, at Start's own DPI, and the rows it
/// shows: carried as they are, never read back from the rounded pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartFrame {
    pub(super) placement: ScreenRectangle,
    pub(super) shadow: ScreenRectangle,
    /// Start's DPI: the screen's, or a smaller scale the frame fits at.
    pub(super) dpi: u32,
    pub(super) rows: u32,
}

impl StartFrame {
    /// Against a bar's Start button, whose bar-local box is `anchor` in the
    /// DIPs of the bar at `bar_dpi`, with the main screen's `rows`.
    pub(super) fn anchored(
        anchor: LogicalRect,
        bar_screen_bounds: ScreenRectangle,
        (bar_dpi, edge): (u32, DockEdge),
        work_area: ScreenRectangle,
        rows: u32,
    ) -> StartFrame {
        let dpi = start_dpi(work_area, bar_dpi, rows);
        let rows = rows_for(rows, work_area, dpi);
        let size = start_size(rows);
        let placement = start_placement(anchor, bar_screen_bounds, (bar_dpi, dpi), edge, size, work_area);
        StartFrame::around(placement, work_area, (dpi, rows))
    }

    /// Centred on a screen of `screen_dpi` with no bar, with the main
    /// screen's `rows`.
    pub(super) fn centred(work_area: ScreenRectangle, screen_dpi: u32, rows: u32) -> StartFrame {
        let dpi = start_dpi(work_area, screen_dpi, rows);
        let rows = rows_for(rows, work_area, dpi);
        let placement = centred_start_placement(start_size(rows), work_area, dpi);
        StartFrame::around(placement, work_area, (dpi, rows))
    }

    fn around(placement: ScreenRectangle, work_area: ScreenRectangle, (dpi, rows): (u32, u32)) -> StartFrame {
        StartFrame {
            placement,
            shadow: shadow_placement(placement, work_area, dpi),
            dpi,
            rows,
        }
    }

    /// Start's size in DIPs: its rows' exact height, whatever the pixels
    /// rounded to.
    pub(super) fn size(&self) -> LogicalSize {
        start_size(self.rows)
    }

    /// Where the panel sits inside the shadow window, in DIPs.
    pub(super) fn panel_in_shadow(&self) -> LogicalRect {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        LogicalRect {
            left: scale.physical_to_logical(self.placement.left - self.shadow.left),
            top: scale.physical_to_logical(self.placement.top - self.shadow.top),
            right: scale.physical_to_logical(self.placement.right - self.shadow.left),
            bottom: scale.physical_to_logical(self.placement.bottom - self.shadow.top),
        }
    }

    /// Where a bar-local `center`, in the DIPs of the bar at `bar_dpi`, falls
    /// along Start's bar-facing edge, in Start's own DIPs.
    pub(super) fn seam_center(
        &self,
        center: LogicalPoint,
        bar_screen_bounds: ScreenRectangle,
        (bar_dpi, edge): (u32, DockEdge),
    ) -> f32 {
        let bar_scale = DpiScale::from_dots_per_inch(bar_dpi);
        let physical = if edge.is_horizontal() {
            bar_screen_bounds.left + bar_scale.logical_to_physical(center.x) - self.placement.left
        } else {
            bar_screen_bounds.top + bar_scale.logical_to_physical(center.y) - self.placement.top
        };
        DpiScale::from_dots_per_inch(self.dpi).physical_to_logical(physical)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartFrame, main_rows};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::LogicalRect;

    /// A second screen to the right of a first one, each 1920 wide.
    const SECOND_SCREEN: ScreenRectangle = ScreenRectangle {
        left: 1920,
        top: 0,
        right: 3840,
        bottom: 1125,
    };

    #[test]
    fn a_frame_on_the_second_screen_keeps_its_whole_shadow_there() {
        let frame = StartFrame::centred(SECOND_SCREEN, 96, 12);
        assert_eq!(frame.placement.left, 2452);
        // The full reach on both sides, inside the second screen's work area.
        assert_eq!(frame.shadow.left, frame.placement.left - 32);
        assert_eq!(frame.shadow.right, frame.placement.right + 32);
        assert!(frame.shadow.left >= SECOND_SCREEN.left);
        assert_eq!(
            frame.panel_in_shadow(),
            LogicalRect {
                left: 32.0,
                top: 20.0,
                right: 888.0,
                bottom: 748.0,
            }
        );
    }

    /// A screen's work area above a bar `thickness` DIP thick at `dpi`.
    fn work_area(width: i32, height: i32, dpi: u32, bar: f32) -> ScreenRectangle {
        let bar = crate::render::DpiScale::from_dots_per_inch(dpi).logical_to_physical(bar);
        ScreenRectangle {
            left: 0,
            top: 0,
            right: width,
            bottom: height - bar,
        }
    }

    #[test]
    fn the_main_screen_gives_the_rows_its_work_area_holds_from_six_to_twelve() {
        let rows = |width, height, dpi, bar| main_rows(work_area(width, height, dpi, bar), dpi);
        let laptop: Vec<u32> = [96, 120].map(|dpi| rows(1366, 768, dpi, 48.0)).into();
        assert_eq!(laptop, [11, 8]);
        let full_hd: Vec<u32> = [96, 120, 144, 168].map(|dpi| rows(1920, 1080, dpi, 48.0)).into();
        assert_eq!(full_hd, [12, 12, 10, 8]);
        let wide: Vec<u32> = [96, 120, 144].map(|dpi| rows(1440, 900, dpi, 48.0)).into();
        assert_eq!(wide, [12, 10, 8], "8 at 150 percent exactly");
        assert_eq!(rows(1366, 768, 96, 0.0), 12, "a side bar leaves the whole height");
        assert_eq!(rows(1280, 600, 144, 48.0), 6, "never under six");
    }

    #[test]
    fn twelve_rows_need_a_work_area_744_dip_tall() {
        let tall = |height| ScreenRectangle { left: 0, top: 0, right: 1920, bottom: height };
        assert_eq!(main_rows(tall(743), 96), 11);
        assert_eq!(main_rows(tall(744), 96), 12);
    }

    #[test]
    fn the_rows_survive_the_pixels_at_every_scale() {
        let screen = ScreenRectangle { left: 0, top: 0, right: 8000, bottom: 8000 };
        for dpi in 96..=480 {
            for rows in 6..=12 {
                let frame = StartFrame::centred(screen, dpi, rows);
                assert_eq!(frame.rows, rows, "{dpi} dpi");
                assert_eq!(crate::ui::rows_within(frame.size().height), rows, "{dpi} dpi, {rows} rows");
            }
        }
    }

    #[test]
    fn a_screen_too_short_for_the_main_rows_shows_the_whole_rows_it_holds() {
        let short = work_area(1366, 768, 96, 48.0);
        let frame = StartFrame::centred(short, 96, 12);
        let size = frame.size();
        assert_eq!(size.height, 152.0 + 48.0 * 11.0);
        assert!(frame.placement.height() <= short.height());
    }

    #[test]
    fn a_frame_at_a_bar_cuts_its_shadow_to_that_bars_work_area() {
        let bar = ScreenRectangle {
            left: 1920,
            top: 1077,
            right: 3840,
            bottom: 1125,
        };
        let work_area = ScreenRectangle {
            bottom: 1077,
            ..SECOND_SCREEN
        };
        let anchor = LogicalRect {
            left: 4.0,
            top: 0.0,
            right: 52.0,
            bottom: 48.0,
        };
        let frame = StartFrame::anchored(anchor, bar, (96, DockEdge::Bottom), work_area, 12);
        assert_eq!((frame.placement.left, frame.placement.bottom), (1928, 1077));
        // Cut at the screen's left edge and above the bar, never past them.
        assert_eq!(frame.shadow.left, 1920);
        assert_eq!(frame.shadow.bottom, 1077);
        assert_eq!(frame.shadow.right, frame.placement.right + 32);
        assert_eq!((frame.size().width, frame.size().height), (856.0, 728.0));
    }
}
