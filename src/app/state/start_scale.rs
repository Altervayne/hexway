//! Start's scale on a screen: the screen's own DPI when the whole frame fits
//! its work area, else the largest quarter step under it that does, never
//! under 100 percent. Quarter steps are the scales Start is already drawn at,
//! so every 4 DIP edge, hairline, icon size and logo row stays on whole
//! pixels. Pure geometry in physical screen pixels.

// -- Crate Imports --
use super::placement::{HEIGHT_ALLOWANCE, WORK_AREA_MARGIN};
use crate::platform::ScreenRectangle;
use crate::render::DpiScale;
use crate::ui::{rows_within, start_size};

/// A quarter of 100 percent, in dots per inch: the step Start's scale falls by.
const QUARTER_STEP: u32 = 24;
/// 100 percent: Start never draws smaller.
const LEAST_DPI: u32 = 96;

/// Start's DPI on a screen of `screen_dpi` whose work area is `work_area`,
/// with the main screen's `rows`: the screen's own DPI, else the largest
/// quarter step under it at which the whole frame fits (a custom scale falls
/// to the step below it first), never under 96 and never above the screen's
/// own. When none fits, the least of them, and the rows give way.
pub(super) fn start_dpi(work_area: ScreenRectangle, screen_dpi: u32, rows: u32) -> u32 {
    let steps = (LEAST_DPI..screen_dpi).rev().filter(|dpi| dpi % QUARTER_STEP == 0);
    std::iter::once(screen_dpi)
        .chain(steps)
        .find(|&dpi| fits(work_area, dpi, rows))
        .unwrap_or(screen_dpi.min(LEAST_DPI))
}

/// Start's width in the DIPs of a bar at `bar_dpi` on that screen when Start
/// draws at a smaller scale than the bar, so it is shorter there; `None` when
/// both share one scale.
pub(super) fn start_width_on_bar(work_area: ScreenRectangle, bar_dpi: u32, rows: u32) -> Option<f32> {
    let dpi = start_dpi(work_area, bar_dpi, rows);
    (dpi != bar_dpi).then(|| start_size(rows).width * dpi as f32 / bar_dpi as f32)
}

/// Whether the whole frame at `rows` fits `work_area` at `dpi`: all its rows
/// under the height allowance, and its width inside the margins on both sides.
fn fits(work_area: ScreenRectangle, dpi: u32, rows: u32) -> bool {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let height = scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE;
    let width = scale.physical_to_logical(work_area.width()) - 2.0 * WORK_AREA_MARGIN;
    rows_within(height) >= rows && width >= start_size(rows).width
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{start_dpi, start_width_on_bar};
    use crate::app::state::start_frame::{StartFrame, main_rows};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::{DpiScale, LogicalPoint, LogicalRect};
    use crate::ui::rows_within;

    /// A screen `width` x `height` pixels, its work area above a bottom bar
    /// `bar` DIP thick at `dpi`.
    fn screen(width: i32, height: i32, dpi: u32, bar: f32) -> ScreenRectangle {
        let bar = DpiScale::from_dots_per_inch(dpi).logical_to_physical(bar);
        ScreenRectangle {
            left: 0,
            top: 0,
            right: width,
            bottom: height - bar,
        }
    }

    /// Start's DPI and rows, centred on `work_area` at `dpi` with the main
    /// screen's `rows`.
    fn drawn(work_area: ScreenRectangle, dpi: u32, rows: u32) -> (u32, u32) {
        let frame = StartFrame::centred(work_area, dpi, (rows, 0.0));
        (frame.dpi, frame.rows)
    }

    #[test]
    fn six_rows_fit_between_a_top_bar_and_a_dock_on_1366_x_768_at_every_scale() {
        for (dpi, drawn_at) in [(96, 96), (120, 120), (144, 120), (168, 96), (192, 96)] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let (top, dock) = (scale.logical_to_physical(32.0), scale.logical_to_physical(88.0));
            // The dock and top bar alone, then over a Windows taskbar of 48.
            for taskbar in [0, scale.logical_to_physical(48.0)] {
                let work_area = ScreenRectangle { left: 0, top, right: 1366, bottom: 768 - dock - taskbar };
                let rows = main_rows(work_area, dpi);
                let (at, shown) = drawn(work_area, dpi, rows);
                // Past 175 percent a taskbar beside the dock leaves room for five.
                let least = if dpi == 192 && taskbar != 0 { 5 } else { 6 };
                assert!(rows >= 6 && shown >= least, "{dpi} dpi over {taskbar}: {shown} rows");
                assert!(taskbar != 0 || at == drawn_at, "{dpi} dpi: drawn at {at}");
                let height = DpiScale::from_dots_per_inch(at).logical_to_physical(crate::ui::start_size(shown).height);
                assert!(height <= work_area.height(), "{dpi} dpi over {taskbar}: between the two bars");
            }
        }
    }

    #[test]
    fn each_screen_draws_start_at_the_largest_quarter_step_it_holds() {
        let main = screen(2560, 1440, 96, 48.0);
        assert_eq!(main_rows(main, 96), 12);
        assert_eq!(drawn(main, 96, 12), (96, 12), "the main screen at its own scale");
        let laptop = screen(1920, 1080, 144, 48.0);
        assert_eq!(drawn(laptop, 144, 12), (120, 12), "150 percent holds 10 rows, 125 all 12");
        let small = screen(1366, 768, 120, 48.0);
        assert_eq!(drawn(small, 120, 12), (96, 11), "100 percent holds 11; the twelfth visits");
        let portrait = screen(1080, 1920, 144, 48.0);
        assert_eq!(drawn(portrait, 144, 12), (96, 12), "720 and 864 DIP across are too narrow");
    }

    #[test]
    fn start_never_draws_under_100_percent() {
        let tiny = screen(800, 600, 144, 48.0);
        assert_eq!(start_dpi(tiny, 144, 12), 96);
        assert_eq!(drawn(tiny, 144, 12), (96, 7), "the whole rows 100 percent holds");
        assert_eq!(drawn(tiny, 96, 12), (96, 7), "a 100 percent screen stays at 100 percent");
    }

    #[test]
    fn start_never_draws_above_its_screen() {
        let huge = ScreenRectangle { left: 0, top: 0, right: 8000, bottom: 8000 };
        for dpi in 72..=480 {
            assert_eq!(start_dpi(huge, dpi, 12), dpi, "{dpi} dpi");
            for (width, height) in [(800, 600), (1366, 768), (1920, 1080), (1080, 1920), (3840, 2160)] {
                let stepped = start_dpi(screen(width, height, dpi, 48.0), dpi, 12);
                let on_a_step = stepped % 24 == 0 && stepped >= 96;
                assert!(stepped == dpi || (stepped < dpi && on_a_step), "{width} x {height} at {dpi}: {stepped}");
            }
        }
    }

    #[test]
    fn a_custom_scale_tries_itself_then_the_quarter_steps_under_it() {
        let tall = |bottom| ScreenRectangle { left: 0, top: 0, right: 1920, bottom };
        assert_eq!(start_dpi(tall(1200), 106, 12), 106, "its own scale while the frame fits");
        assert_eq!(start_dpi(tall(800), 106, 12), 96, "then 100 percent, the step under 110");
        assert_eq!(start_dpi(tall(1000), 130, 12), 120, "125 percent, the first step under 135");
    }

    #[test]
    fn the_main_screen_keeps_its_own_scale_unless_it_cannot_hold_start() {
        let ordinary = [
            (1366, 768, [96, 120].as_slice()),
            (1440, 900, [96, 120, 144].as_slice()),
            (1920, 1080, [96, 120, 144, 168].as_slice()),
            (2560, 1440, [96, 120, 144, 168].as_slice()),
        ];
        for (width, height, scales) in ordinary {
            for &dpi in scales {
                let main = screen(width, height, dpi, 48.0);
                assert_eq!(start_dpi(main, dpi, main_rows(main, dpi)), dpi, "{width} x {height} at {dpi}");
            }
        }
        let short = screen(1280, 600, 144, 48.0);
        assert_eq!(drawn(short, 144, main_rows(short, 144)), (96, 6), "six rows need 100 percent");
        let beside_a_wide_bar = ScreenRectangle { left: 300, top: 0, right: 1280, bottom: 800 };
        let rows = main_rows(beside_a_wide_bar, 120);
        assert_eq!(drawn(beside_a_wide_bar, 120, rows), (96, 9), "784 DIP across is too narrow");
    }

    #[test]
    fn a_stepped_frame_anchors_at_the_bars_scale_and_sizes_at_its_own() {
        // A 150 percent laptop to the right of the main screen, its bar 48 DIP.
        let bar = ScreenRectangle { left: 2560, top: 1008, right: 4480, bottom: 1080 };
        let work_area = ScreenRectangle { left: 2560, top: 0, right: 4480, bottom: 1008 };
        let anchor = LogicalRect { left: 100.0, top: 0.0, right: 148.0, bottom: 48.0 };
        let frame = StartFrame::anchored(anchor, bar, (144, DockEdge::Bottom), work_area, (12, 0.0));
        assert_eq!((frame.dpi, frame.rows), (120, 12));
        // The button's edge 150 pixels in, flush on the bar, 856 x 728 at 125.
        let placement = ScreenRectangle { left: 2710, top: 98, right: 3780, bottom: 1008 };
        assert_eq!(frame.placement, placement);
        // The shadow's reach at 125 too, cut at the bar.
        let shadow = ScreenRectangle { left: 2670, top: 73, right: 3820, bottom: 1008 };
        assert_eq!(frame.shadow, shadow);
        let panel = LogicalRect { left: 32.0, top: 20.0, right: 888.0, bottom: 748.0 };
        assert_eq!(frame.panel_in_shadow(), panel, "the same DIPs as at the screen's own scale");
        // The logo 120 bar DIP in is 180 pixels, 30 inside Start: 24 of its DIPs.
        let logo = LogicalPoint { x: 120.0, y: 24.0 };
        assert_eq!(frame.seam_center(logo, bar, (144, DockEdge::Bottom)), 24.0);
        // Pushed against the work area's far side, 8 DIP off it at 125: 10 pixels.
        let far = LogicalRect { left: 1800.0, top: 0.0, right: 1848.0, bottom: 48.0 };
        let frame = StartFrame::anchored(far, bar, (144, DockEdge::Bottom), work_area, (12, 0.0));
        assert_eq!(frame.placement.right, work_area.right - 10);
    }

    #[test]
    fn a_stepped_frame_on_a_side_bar_finds_the_logo_at_the_bars_scale() {
        // The same laptop, its bar 48 DIP on the left.
        let bar = ScreenRectangle { left: 2560, top: 0, right: 2632, bottom: 1080 };
        let work_area = ScreenRectangle { left: 2632, top: 0, right: 4480, bottom: 1080 };
        let anchor = LogicalRect { left: 0.0, top: 100.0, right: 48.0, bottom: 148.0 };
        let frame = StartFrame::anchored(anchor, bar, (144, DockEdge::Left), work_area, (12, 0.0));
        assert_eq!((frame.dpi, frame.rows), (120, 12));
        assert_eq!((frame.placement.left, frame.placement.top), (2632, 150), "flush, at the button's edge");
        // The logo 120 bar DIP down is 180 pixels, 30 inside Start: 24 of its DIPs.
        let logo = LogicalPoint { x: 24.0, y: 120.0 };
        assert_eq!(frame.seam_center(logo, bar, (144, DockEdge::Left)), 24.0);
    }

    #[test]
    fn the_rows_survive_the_pixels_at_every_stepped_scale() {
        let laptop = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1008 };
        let mut stepped = 0;
        for dpi in [144, 168, 192] {
            for rows in 6..=12 {
                let frame = StartFrame::centred(laptop, dpi, (rows, 0.0));
                let size = frame.size();
                stepped += usize::from(frame.dpi < dpi);
                assert_eq!(frame.rows, rows_within(size.height), "{dpi} dpi, {rows} rows");
                let height = DpiScale::from_dots_per_inch(frame.dpi).logical_to_physical(size.height);
                assert_eq!(frame.placement.height(), height, "{dpi} dpi, {rows} rows");
            }
        }
        assert!(stepped > 0, "the sweep steps the scale");
    }

    #[test]
    fn start_is_shorter_on_a_bar_only_when_it_draws_smaller() {
        let laptop = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1008 };
        assert_eq!(start_width_on_bar(laptop, 144, 12), Some(856.0 * 120.0 / 144.0));
        assert_eq!(start_width_on_bar(screen(2560, 1440, 96, 48.0), 96, 12), None);
    }
}
