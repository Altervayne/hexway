//! Where the run chip goes: by the Start button of the bar the run started
//! from (or the first bar; the top one of two, by its run cell), or, with no
//! bar, in the
//! corner of the screen a line names, else of the screen the person works on;
//! at that screen's scale, with the edge it comes in from.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_stand::clear_of_docks;
use super::super::bar_parts::notice_part;
use super::super::chip_place::{chip_in_corner, chip_placement};
use crate::config::{BarPart, DockEdge};
use crate::platform::{ScreenRectangle, WindowHandle, active_monitor};
use crate::render::DpiScale;

impl AppState {
    /// The bar the chip sits on: the one the run started from, else the
    /// first, or the top bar beside it.
    pub(in crate::app::state) fn chip_bar(&self) -> Option<WindowHandle> {
        let started = self.bars.iter().position(|bar| Some(bar.handle) == self.runs.started_from);
        self.bars.get(notice_part(&self.bars, started.unwrap_or(0))).map(|bar| bar.handle)
    }

    /// A copied measurement's History link: the panel of the chip's bar when
    /// it shows History, else the history window.
    pub(super) fn open_history_from_run_chip(&mut self) {
        let handle = self.chip_bar();
        let screen = self.bars.iter().find(|bar| Some(bar.handle) == handle).map(|bar| bar.monitor_bounds);
        self.open_history_link(screen);
    }

    /// The chip's window size on a work area `work_area` wide at `scale`, in
    /// physical pixels.
    fn chip_size(&self, scale: DpiScale, work_area: ScreenRectangle) -> (i32, i32) {
        let measure = self.render_device.text_core().measure_context();
        let screen_width = scale.physical_to_logical(work_area.width());
        let (width, height) = self.runs.chip.chip.window_size(&measure, screen_width);
        (scale.logical_to_physical(width), scale.logical_to_physical(height))
    }

    /// Where the chip goes, at what DPI, and the edge of the bar it comes in
    /// from: by its bar's Start button, or, with no bar, in the corner of the
    /// screen the person works on.
    pub(super) fn chip_spot(&self) -> Option<(ScreenRectangle, u32, Option<DockEdge>)> {
        let chip_bar = self.chip_bar();
        let Some(bar) = self.bars.iter().find(|bar| Some(bar.handle) == chip_bar) else {
            let monitor = self.runs.chip.screen.clone().or_else(active_monitor)?;
            let work_area = clear_of_docks(&self.bars, monitor.bounds, monitor.work_area);
            let size = self.chip_size(DpiScale::from_dots_per_inch(monitor.dpi), work_area);
            return Some((chip_in_corner(work_area, size), monitor.dpi, None));
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let stand = bar.stand();
        let work_area = stand.work_area;
        let scale = DpiScale::from_dots_per_inch(dpi);
        // A top bar holds it by the run's cell, or else at its end.
        let top_bar = bar.spec.part == BarPart::TopBar;
        let anchor = if top_bar { bar.bar.run_cell() } else { bar.bar.start_button_anchor().map(|anchor| anchor.rect) };
        let band = bar.band();
        let resting = if top_bar { band.right } else { band.left };
        let size = self.chip_size(scale, work_area);
        let center = anchor.map_or((resting, band.top), |rect| {
            (
                bar_bounds.left + scale.logical_to_physical((rect.left + rect.right) / 2.0),
                bar_bounds.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0),
            )
        });
        Some((chip_placement(edge, stand.bounds, center, work_area, size), dpi, Some(edge)))
    }
}
