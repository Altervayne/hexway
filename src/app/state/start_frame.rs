//! One open's frame: where Start goes and where its shadow window goes, both
//! from the one work area Start was placed in, so the shadow is never cut to
//! another screen's work area. Start's height is its rows: as many as the
//! main screen's work area holds (from 6 to 12, read again on each display
//! or settings change, never stored). A screen that cannot hold them draws
//! Start at a smaller scale (`start_scale`), and one too small even at 100
//! percent shows the whole rows it holds, so nothing is cut or scrolls; what
//! such a screen cannot show visits a later page. The notch's avatar hangs
//! above the frame: the window grows up by its overhang, which a tall Start
//! pays for with a row, never one under its fewest. Pure geometry in
//! physical screen pixels.

// -- Crate Imports --
use super::placement::{
    HEIGHT_ALLOWANCE, centred_start_placement, clamp_rectangle_into, inset_except, shadow_placement, start_placement,
};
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

/// Start's rows on `work_area` with the main screen's `rows`, `overhang`
/// DIPs kept free above the frame: the whole rows the work area holds when
/// that is fewer, never under one.
fn rows_for(rows: u32, work_area: ScreenRectangle, dpi: u32, overhang: f32) -> u32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let available = scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE - overhang;
    rows.min(rows_within(available)).max(1)
}

/// Start's rows with the notch's `overhang` and the overhang it keeps. The
/// notch may cost Start a row, never one that takes it under its fewest
/// rows: there Start keeps its rows and no overhang, and draws no notch.
pub(super) fn notch_rows(rows: u32, work_area: ScreenRectangle, dpi: u32, overhang: f32) -> (u32, f32) {
    let plain = rows_for(rows, work_area, dpi, 0.0);
    let notched = rows_for(rows, work_area, dpi, overhang);
    match notched == plain || notched >= FEWEST_MAIN_ROWS {
        true => (notched, overhang),
        false => (plain, 0.0),
    }
}

/// Start's rectangle and its shadow's, at Start's own DPI, and the rows it
/// shows: carried as they are, never read back from the rounded pixels.
/// Start's window is its frame grown up by the notch's overhang.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartFrame {
    pub(super) placement: ScreenRectangle,
    /// Start's window: the frame and the overhang's margin above it.
    pub(super) window: ScreenRectangle,
    pub(super) shadow: ScreenRectangle,
    /// Start's DPI: the screen's, or a smaller scale the frame fits at.
    pub(super) dpi: u32,
    pub(super) rows: u32,
    /// The margin above the frame in DIPs, on whole pixels; zero without a
    /// notch or where the notch has no room.
    pub(super) overhang: f32,
}

impl StartFrame {
    /// Against a bar's Start button, whose bar-local box is `anchor` in the
    /// DIPs of the bar at `bar_dpi`, with the main screen's `rows` and the
    /// notch's `overhang` (zero without one).
    pub(super) fn anchored(
        anchor: LogicalRect,
        bar_screen_bounds: ScreenRectangle,
        (bar_dpi, edge): (u32, DockEdge),
        work_area: ScreenRectangle,
        (rows, overhang): (u32, f32),
    ) -> StartFrame {
        let dpi = start_dpi(work_area, bar_dpi, rows);
        let (rows, overhang) = notch_rows(rows, work_area, dpi, overhang);
        let size = start_size(rows);
        let placement = start_placement(anchor, bar_screen_bounds, (bar_dpi, dpi), edge, size, work_area);
        StartFrame::around(placement, work_area, (dpi, rows), (overhang, Some(edge)))
    }

    /// Centred on a screen of `screen_dpi` with no bar, with the main
    /// screen's `rows` and the notch's `overhang` (zero without one).
    pub(super) fn centred(work_area: ScreenRectangle, screen_dpi: u32, (rows, overhang): (u32, f32)) -> StartFrame {
        let dpi = start_dpi(work_area, screen_dpi, rows);
        let (rows, overhang) = notch_rows(rows, work_area, dpi, overhang);
        let placement = centred_start_placement(start_size(rows), work_area, dpi);
        StartFrame::around(placement, work_area, (dpi, rows), (overhang, None))
    }

    /// The frame at `placement` with the overhang's margin above it, moved
    /// down as far as the margin needs to stay in the work area.
    fn around(
        placement: ScreenRectangle,
        work_area: ScreenRectangle,
        (dpi, rows): (u32, u32),
        (overhang, flush): (f32, Option<DockEdge>),
    ) -> StartFrame {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let margin = scale.logical_to_physical(overhang);
        let grown = ScreenRectangle { top: placement.top - margin, ..placement };
        let window = clamp_rectangle_into(grown, inset_except(work_area, flush, scale));
        let placement = ScreenRectangle { top: window.top + margin, ..window };
        StartFrame {
            placement,
            window,
            shadow: shadow_placement(placement, work_area, dpi),
            dpi,
            rows,
            overhang: scale.physical_to_logical(margin),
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
    use super::start_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::{LogicalRect, LogicalSize};

    #[test]
    fn start_from_a_top_bar_s_corner_opens_downward_8_under_it_on_every_screen() {
        let anchor = LogicalRect { left: 0.0, top: 0.0, right: 48.0, bottom: 40.0 };
        let size = LogicalSize { width: 600.0, height: 440.0 };
        for (screen_left, dpi) in [(0, 96), (1920, 96), (-2560, 144), (1366, 192)] {
            let pixels = |dips: i32| dips * dpi / 96;
            let bar = ScreenRectangle { left: screen_left, top: 0, right: screen_left + 1920, bottom: pixels(32) };
            let work_area = ScreenRectangle { top: bar.bottom, bottom: 1440 - pixels(88), ..bar };
            let dpi = dpi as u32;
            let placed = start_placement(anchor, bar, (dpi, dpi), DockEdge::Top, size, work_area);
            let gap = pixels(8);
            assert_eq!((placed.left, placed.top), (screen_left + gap, bar.bottom + gap), "{dpi} dpi");
            assert!(placed.bottom <= work_area.bottom - gap, "{dpi} dpi: clear of the dock");
        }
    }
}
