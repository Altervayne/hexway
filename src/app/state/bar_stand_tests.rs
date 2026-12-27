//! The tests of what surfaces stand off: a bar's band, a dock's plate, and a
//! dock that hides, out or away.

use super::bar_stand::{BarStand, above_band, above_docks, inset_in_band, stand_on};
use super::chip_place::chip_placement;
use super::placement::start_placement;
use super::start_frame::{StartFrame, main_rows};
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

#[test]
fn what_opens_from_a_dock_that_spreads_stands_off_its_plate_over_the_strip_and_off_the_bar_on_it() {
    for dpi in [96, 120, 144, 168, 192] {
        let pixels = |logical: f32| DpiScale::from_dots_per_inch(dpi).logical_to_physical(logical);
        let screen = rectangle(0, 0, 2560, 1440);
        let band = ScreenRectangle { top: screen.bottom - pixels(71.0), ..screen };
        let work_area = ScreenRectangle { top: pixels(32.0), bottom: band.top, ..screen };
        let window = window_over(DockEdge::Bottom, band, pixels(57.0));
        for (ground, over) in [(57.0, 0.0), (49.0, 8.0)] {
            let stand = stand_on(band, work_area, inset_in_band(window, band, pixels(ground)));
            assert!((stand.bounds.top - (band.top - pixels(over))).abs() <= 1, "{dpi} {ground}: {stand:?}");
            assert_eq!(stand.work_area, work_area, "the strip stays where it is");
            let chip = chip_placement(DockEdge::Bottom, stand.bounds, (1280, band.top + 30), stand.work_area, (300, 200));
            assert!(chip.bottom <= stand.bounds.top, "{dpi} {ground}: {chip:?}");
        }
    }
}

#[test]
fn what_opens_from_a_dock_that_hides_stands_where_it_would_if_the_dock_stayed() {
    for (dpi, screen) in [(96, rectangle(0, 0, 1024, 768)), (144, rectangle(0, 0, 1024, 768)), (144, rectangle(-1920, 0, 0, 1080))] {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let pixels = |logical: f32| scale.logical_to_physical(logical);
        let band = ScreenRectangle { top: screen.bottom - pixels(88.0), ..screen };
        let free = ScreenRectangle { top: screen.top + pixels(32.0), ..screen };
        let reserved = ScreenRectangle { bottom: band.top, ..free };
        let hiding = stand_on(band, above_band(free, band), pixels(9.0));
        assert_eq!(hiding, stand_on(band, above_band(reserved, band), pixels(9.0)), "{dpi} {screen:?}");
        let plate = band.top + pixels(9.0);
        assert_eq!((hiding.bounds.top, hiding.work_area.bottom), (plate, plate));

        let button = LogicalRect { left: 300.0, top: 41.0, right: 356.0, bottom: 120.0 };
        let window = window_over(DockEdge::Bottom, band, pixels(40.0));
        let start = StartFrame::anchored(button, window, (dpi, DockEdge::Bottom), hiding.work_area, (12, 0.0));
        assert!(start.placement.bottom <= plate && start.placement.top >= free.top, "{dpi} {screen:?} {:?}", start.placement);
        let chip = chip_placement(DockEdge::Bottom, hiding.bounds, (screen.left + 500, band.top + 40), hiding.work_area, (300, 200));
        assert!(chip.bottom <= plate, "{dpi}: {chip:?}");
    }
    let other = rectangle(0, 32, 1024, 600);
    assert_eq!(above_band(other, rectangle(0, 680, 1024, 768)), other, "another app's band is higher");
}

#[test]
fn start_from_a_key_or_the_top_bar_ends_above_a_dock_that_is_out_and_has_it_all_while_it_is_away() {
    for (dpi, screen) in [(96, rectangle(0, 0, 1024, 768)), (144, rectangle(0, 0, 1024, 768)), (144, rectangle(0, 0, 1920, 1080))] {
        let pixels = |logical: f32| DpiScale::from_dots_per_inch(dpi).logical_to_physical(logical);
        let band = ScreenRectangle { top: screen.bottom - pixels(88.0), ..screen };
        let bar = ScreenRectangle { bottom: pixels(32.0), ..screen };
        let free = ScreenRectangle { top: bar.bottom, ..screen };
        let opened = |out: bool| {
            let area = above_docks(free, [(band, out)].into_iter());
            let rows = main_rows(free, dpi);
            let button = LogicalRect { left: 8.0, top: 0.0, right: 40.0, bottom: 32.0 };
            let hung = StartFrame::anchored(button, bar, (dpi, DockEdge::Top), area, (rows, 0.0));
            (area, hung, StartFrame::centred(area, dpi, (rows, 0.0)))
        };
        let (area, hung, centred) = opened(true);
        assert_eq!(area.bottom, band.top, "{dpi} {screen:?}");
        for frame in [&hung, &centred] {
            assert!(frame.placement.bottom <= band.top && frame.placement.top >= free.top, "{dpi} {:?}", frame.placement);
            assert!(frame.shadow.bottom <= band.top, "its shadow neither");
        }
        let (away, hung_free, centred_free) = opened(false);
        assert_eq!(away, free, "{dpi} {screen:?}");
        assert!(hung_free.placement.height() >= hung.placement.height(), "no less room than beside the dock");
        assert!(hung_free.placement.bottom <= free.bottom && centred_free.placement.bottom <= free.bottom);
    }
}

#[test]
fn every_surface_a_bar_opens_reads_the_work_area_beside_that_bar() {
    for (name, source) in [
        ("jump_menu.rs", include_str!("flyout/jump_menu.rs")),
        ("card_owners.rs", include_str!("status/card_owners.rs")),
        ("banner_restack.rs", include_str!("tray/tray_balloons/banner_restack.rs")),
    ] {
        let clear = source.contains("clear_of_docks(&self.bars, ") && source.contains(".work_area_beside()");
        assert!(!source.contains("monitor_work_area()") && clear, "{name}");
    }
    for (name, source) in [
        ("flyout_place.rs", include_str!("flyout/flyout_place.rs")),
        ("submenu.rs", include_str!("flyout/submenu.rs")),
        ("panel_window.rs", include_str!("status/panel_window.rs")),
        ("start_refit.rs", include_str!("start_refit.rs")),
    ] {
        assert!(!source.contains("monitor_work_area()") && source.contains(".stand_among(&self.bars)"), "{name}");
    }
    let start = include_str!("start_refit.rs");
    let on_no_bar = "clear_of_docks(&self.bars, monitor.bounds, monitor.work_area)";
    assert!(start.contains(on_no_bar), "from a key, on no bar");
    assert!(include_str!("run_chip/chip_spot.rs").contains(on_no_bar));
    // Too small to reach from one edge of the screen to the other.
    assert!(include_str!("tray/tray_drag.rs").contains("bar.work_area_beside()"));
    for (name, source) in [
        ("chip_spot.rs", include_str!("run_chip/chip_spot.rs")),
        ("notice_window.rs", include_str!("screens/notice_window.rs")),
        ("snap_chip.rs", include_str!("screen_tool/snap_chip.rs")),
        ("card_window.rs", include_str!("update/card_window.rs")),
    ] {
        assert!(!source.contains("monitor_work_area()") && source.contains("bar.stand()"), "{name}");
    }
}
