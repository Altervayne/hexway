//! Where the clipboard history's panel stands: where Start does. From a bar
//! it opens at the Start button, flush on a docked band with its seam under
//! the logo, or standing off an island, a dock or a corner; with no bar it is
//! centred on the screen Start uses. It takes the scale of its bar or its
//! screen, and is made smaller where the work area has no room for it.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_stand::clear_of_docks;
use super::super::chip_place::clear_of_chip;
use super::super::placement::{HEIGHT_ALLOWANCE, centred_start_placement, start_placement};
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalSize, TextStyle};
use crate::ui::{BOARD_SIZE, BoardPanel, PANEL_MARGIN, PanelFrame, StartAnchor, StatusPanel};

/// The bar a panel opens from: its rectangle, its scale and its edge.
#[derive(Clone, Copy, Debug)]
struct BesideBar {
    bounds: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
}

/// What the panel may take of `work_area` at `dpi`.
fn most_size(work_area: ScreenRectangle, dpi: u32) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    LogicalSize {
        width: scale.physical_to_logical(work_area.width()) - HEIGHT_ALLOWANCE,
        height: scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE,
    }
}

/// The panel of `size` at `anchor` on `bar`, and where the logo falls along
/// it, in its own DIPs, on a docked band.
fn at_bar(anchor: StartAnchor, bar: BesideBar, size: LogicalSize, work_area: ScreenRectangle) -> (ScreenRectangle, Option<f32>) {
    let BesideBar { bounds, dpi, edge } = bar;
    let panel = start_placement(anchor.rect, bounds, (dpi, dpi), edge, size, work_area);
    let scale = DpiScale::from_dots_per_inch(dpi);
    let seam = anchor.seam_center.map(|center| {
        scale.physical_to_logical(match edge.is_horizontal() {
            true => bounds.left + scale.logical_to_physical(center.x) - panel.left,
            false => bounds.top + scale.logical_to_physical(center.y) - panel.top,
        })
    });
    (panel, seam)
}

/// The window around `panel`: its shadow's room on every side but the `flush`
/// one.
fn window_around(panel: ScreenRectangle, flush: Option<DockEdge>, dpi: u32) -> ScreenRectangle {
    let margin = DpiScale::from_dots_per_inch(dpi).logical_to_physical(PANEL_MARGIN);
    let on = |side| if flush == Some(side) { 0 } else { margin };
    ScreenRectangle {
        left: panel.left - on(DockEdge::Left),
        top: panel.top - on(DockEdge::Top),
        right: panel.right + on(DockEdge::Right),
        bottom: panel.bottom + on(DockEdge::Bottom),
    }
}

/// Give `panel` its frame and its size within `most`, and return that size.
fn fit(panel: &mut BoardPanel, flush: Option<DockEdge>, most: LogicalSize, measure: &dyn Fn(&str, TextStyle) -> f32) -> LogicalSize {
    let frame = PanelFrame { flush, seam: None, ..panel.frame() };
    panel.set_frame(frame.clone());
    panel.fit_within(frame.window_size(most));
    panel.fit_text(measure);
    LogicalSize { width: most.width.min(BOARD_SIZE.width), height: most.height.min(BOARD_SIZE.height) }
}

impl AppState {
    /// Place the panel where Start stands and draw it; close it when its bar,
    /// that bar's Start button or its screen is gone.
    pub(in crate::app::state) fn place_and_draw_board(&mut self) {
        let Some((handle, _)) = self.status_flyout.opened_for else {
            return;
        };
        let text = self.render_device.text_core().measure_context();
        let measure = |words: &str, style| text.measure_text(words, style).width;
        let bar = self.bars.iter().find(|bar| bar.handle == handle);
        let Some(StatusPanel::Hexboard(panel)) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let (window, dpi) = match (bar, &self.hexboard.board.screen) {
            (Some(bar), _) => {
                let Some(anchor) = bar.bar.start_button_anchor_for(BOARD_SIZE.width) else {
                    return self.close_status_flyout(true);
                };
                let work_area = bar.stand_among(&self.bars).work_area;
                let beside = BesideBar { bounds: handle.screen_bounds(), dpi: bar.dpi, edge: bar.spec.edge };
                let flush = anchor.seam_center.map(|_| beside.edge);
                let size = fit(panel, flush, most_size(work_area, bar.dpi), &measure);
                let (placed, seam) = at_bar(anchor, beside, size, work_area);
                panel.set_frame(PanelFrame { flush, seam, ..panel.frame() });
                let window = window_around(placed, flush, bar.dpi);
                (clear_of_chip(beside.edge, window, self.runs.chip.bounds(), work_area), bar.dpi)
            }
            (None, Some(screen)) => {
                let work_area = clear_of_docks(&self.bars, screen.bounds, screen.work_area);
                let size = fit(panel, None, most_size(work_area, screen.dpi), &measure);
                (window_around(centred_start_placement(size, work_area, screen.dpi), None, screen.dpi), screen.dpi)
            }
            (None, None) => return self.close_status_flyout(true),
        };
        self.hexboard.board.dpi = dpi;
        self.draw_status_at(window, dpi);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BesideBar, at_bar, most_size, window_around};
    use crate::app::state::placement::centred_start_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::{BOARD_SIZE, StartAnchor};

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn bar(height: i32, dpi: u32) -> (BesideBar, ScreenRectangle) {
        let bounds = ScreenRectangle { top: 1080 - height, ..SCREEN };
        (BesideBar { bounds, dpi, edge: DockEdge::Bottom }, ScreenRectangle { bottom: bounds.top, ..SCREEN })
    }

    fn anchor(left: f32, seam: bool) -> StartAnchor {
        StartAnchor {
            rect: LogicalRect { left, top: 0.0, right: left + 40.0, bottom: 40.0 },
            seam_center: seam.then_some(LogicalPoint { x: left + 20.0, y: 20.0 }),
        }
    }

    #[test]
    fn on_a_docked_bar_it_stands_flush_with_its_seam_under_the_logo_at_any_scale() {
        for dpi in [96, 144] {
            let scaled = |length: f32| (length * dpi as f32 / 96.0) as i32;
            let (beside, work_area) = bar(scaled(40.0), dpi);
            let (panel, seam) = at_bar(anchor(100.0, true), beside, BOARD_SIZE, work_area);
            assert_eq!((panel.width(), panel.height()), (scaled(700.0), scaled(500.0)));
            assert_eq!((panel.left, panel.bottom, seam), (scaled(100.0), work_area.bottom, Some(20.0)));
            let window = window_around(panel, Some(DockEdge::Bottom), dpi);
            assert_eq!(window.bottom, panel.bottom, "no room for a shadow over the bar");
            assert!(window.left < panel.left && window.top < panel.top && window.right > panel.right);
        }
    }

    #[test]
    fn at_the_end_of_a_bar_it_stays_on_the_screen_and_the_seam_stays_under_the_logo() {
        let (beside, work_area) = bar(40, 96);
        let (panel, seam) = at_bar(anchor(1870.0, true), beside, BOARD_SIZE, work_area);
        assert_eq!((panel.right, seam), (1912, Some(1890.0 - panel.left as f32)));
        assert_eq!(at_bar(anchor(1870.0, false), beside, BOARD_SIZE, work_area).1, None, "no seam off the band");
    }

    #[test]
    fn a_small_screen_makes_it_smaller_and_no_bar_centres_it() {
        let small = ScreenRectangle { left: 0, top: 0, right: 1366, bottom: 700 };
        let most = most_size(small, 192);
        assert_eq!((most.width, most.height), (667.0, 334.0));
        let centred = centred_start_placement(BOARD_SIZE, SCREEN, 96);
        assert_eq!((centred.left, centred.right), (610, 1310));
    }
}
