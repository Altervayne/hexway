//! Where the run chip goes: by the Start button of the bar the run started
//! from (or the first bar, the top one of two), or, with no bar, in the
//! corner of the screen a line names, else of the screen the person works on;
//! at that screen's scale, with the edge it comes in from.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::notice_part;
use super::super::chip_place::{chip_in_corner, chip_placement};
use crate::config::DockEdge;
use crate::platform::{ScreenRectangle, WindowHandle, active_monitor};
use crate::render::DpiScale;

impl AppState {
    /// The bar the chip sits on: the one the run started from, else the
    /// first, or the top bar beside it.
    pub(in crate::app::state) fn chip_bar(&self) -> Option<WindowHandle> {
        let started = self.runs.started_from.filter(|window| self.bars.iter().any(|bar| bar.handle == *window));
        started.or_else(|| self.bars.get(notice_part(&self.bars, 0)).map(|bar| bar.handle))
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
            let size = self.chip_size(DpiScale::from_dots_per_inch(monitor.dpi), monitor.work_area);
            return Some((chip_in_corner(monitor.work_area, size), monitor.dpi, None));
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let anchor = bar.bar.start_button_anchor().map(|anchor| anchor.rect);
        let size = self.chip_size(scale, work_area);
        let center = anchor.map_or((bar_bounds.left, bar_bounds.top), |rect| {
            (
                bar_bounds.left + scale.logical_to_physical((rect.left + rect.right) / 2.0),
                bar_bounds.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0),
            )
        });
        Some((chip_placement(edge, bar_bounds, center, work_area, size), dpi, Some(edge)))
    }
}
