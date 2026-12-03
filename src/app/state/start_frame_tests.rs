//! Start's frame: the rows a screen gives it and where its shadow falls.

use super::start_frame::{StartFrame, main_rows};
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
    let frame = StartFrame::centred(SECOND_SCREEN, 96, (12, 0.0));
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
            let frame = StartFrame::centred(screen, dpi, (rows, 0.0));
            assert_eq!(frame.rows, rows, "{dpi} dpi");
            assert_eq!(crate::ui::rows_within(frame.size().height), rows, "{dpi} dpi, {rows} rows");
        }
    }
}

#[test]
fn a_screen_too_short_for_the_main_rows_shows_the_whole_rows_it_holds() {
    let short = work_area(1366, 768, 96, 48.0);
    let frame = StartFrame::centred(short, 96, (12, 0.0));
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
    let frame = StartFrame::anchored(anchor, bar, (96, DockEdge::Bottom), work_area, (12, 0.0));
    assert_eq!((frame.placement.left, frame.placement.bottom), (1928, 1077));
    // Cut at the screen's left edge and above the bar, never past them.
    assert_eq!(frame.shadow.left, 1920);
    assert_eq!(frame.shadow.bottom, 1077);
    assert_eq!(frame.shadow.right, frame.placement.right + 32);
    assert_eq!((frame.size().width, frame.size().height), (856.0, 728.0));
}
