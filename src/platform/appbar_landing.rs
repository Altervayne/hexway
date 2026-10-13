//! Whether a position Explorer was asked to set for one of Hexway's bars
//! took, since Explorer answers every appbar copy alike. It took when a bar
//! heard `ABN_POSCHANGED` during that very send, or when the work area of
//! the band's screen stops exactly at the inner edge of the innermost of
//! Hexway's bands on that edge: a work area stopping short of it is a stale
//! reservation, and one reaching past it is none. The bands Hexway holds are
//! kept here as each position is set and forgotten as each bar is removed.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows::Win32::UI::Shell::{ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP};

// -- Crate Imports --
use super::monitor::ScreenRectangle;

/// One band a bar of Hexway's holds.
#[derive(Clone, Copy)]
struct HeldBand {
    window: isize,
    edge: u32,
    screen: ScreenRectangle,
    band: ScreenRectangle,
}

thread_local! {
    static BANDS: RefCell<Vec<HeldBand>> = const { RefCell::new(Vec::new()) };
    /// How many `ABN_POSCHANGED` the bars have heard.
    static POSITION_CHANGES: Cell<u32> = const { Cell::new(0) };
}

/// A bar heard `ABN_POSCHANGED`.
pub(super) fn note_position_changed() {
    POSITION_CHANGES.with(|heard| heard.set(heard.get().wrapping_add(1)));
}

/// How many `ABN_POSCHANGED` the bars have heard so far.
pub(super) fn position_changes() -> u32 {
    POSITION_CHANGES.with(Cell::get)
}

/// The bar `window` now holds `band` on `edge`.
pub(super) fn note_band(window: isize, edge: u32, band: RECT) {
    let Some((screen, _)) = screen_at(&band) else {
        return;
    };
    let held = HeldBand { window, edge, screen, band: rectangle(band) };
    BANDS.with(|bands| {
        let mut bands = bands.borrow_mut();
        bands.retain(|other| other.window != window);
        bands.push(held);
    });
}

/// The bar `window` holds no band any more.
pub(super) fn forget_band(window: isize) {
    BANDS.with(|bands| bands.borrow_mut().retain(|other| other.window != window));
}

/// Whether the position just set for `window` at `band` on `edge` took,
/// `changes` being the count of `ABN_POSCHANGED` before and after the send.
pub(super) fn band_took(window: isize, edge: u32, band: RECT, changes: (u32, u32)) -> bool {
    let Some((screen, work_area)) = screen_at(&band) else {
        return changes.0 != changes.1;
    };
    let others: Vec<ScreenRectangle> = BANDS.with(|bands| {
        bands
            .borrow()
            .iter()
            .filter(|other| other.window != window && other.edge == edge && other.screen == screen)
            .map(|other| other.band)
            .collect()
    });
    position_set(edge, rectangle(band), &others, (screen, work_area), changes)
}

/// The rule: heard during the send, or the work area stops exactly at the
/// innermost inner edge of `band` and the `others` on that edge of `screen`.
fn position_set(
    edge: u32,
    band: ScreenRectangle,
    others: &[ScreenRectangle],
    (screen, work_area): (ScreenRectangle, ScreenRectangle),
    (before, after): (u32, u32),
) -> bool {
    if after != before {
        return true;
    }
    let inner = |band: ScreenRectangle| depth(edge, screen, band);
    let innermost = others.iter().copied().map(inner).fold(inner(band), |deepest, depth| match (deepest, depth) {
        (Some(deepest), Some(depth)) => Some(deepest.max(depth)),
        _ => None,
    });
    innermost.is_some() && innermost == work_depth(edge, screen, work_area)
}

/// How far in from the screen's edge at `edge` the band's inner edge lies.
fn depth(edge: u32, screen: ScreenRectangle, band: ScreenRectangle) -> Option<i32> {
    match edge {
        ABE_BOTTOM => Some(screen.bottom - band.top),
        ABE_TOP => Some(band.bottom - screen.top),
        ABE_LEFT => Some(band.right - screen.left),
        ABE_RIGHT => Some(screen.right - band.left),
        _ => None,
    }
}

/// How far in from the screen's edge at `edge` the work area starts.
fn work_depth(edge: u32, screen: ScreenRectangle, work_area: ScreenRectangle) -> Option<i32> {
    match edge {
        ABE_BOTTOM => Some(screen.bottom - work_area.bottom),
        ABE_TOP => Some(work_area.top - screen.top),
        ABE_LEFT => Some(work_area.left - screen.left),
        ABE_RIGHT => Some(screen.right - work_area.right),
        _ => None,
    }
}

/// The screen `rect` is on, or nearest to, and its work area.
fn screen_at(rect: &RECT) -> Option<(ScreenRectangle, ScreenRectangle)> {
    // SAFETY: any rectangle; the nearest-monitor flag always yields one.
    let monitor = unsafe { MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST) };
    let mut information = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a monitor handle from the system and a sized MONITORINFO.
    let read = unsafe { GetMonitorInfoW(monitor, &mut information) }.as_bool();
    read.then(|| (rectangle(information.rcMonitor), rectangle(information.rcWork)))
}

fn rectangle(rect: RECT) -> ScreenRectangle {
    ScreenRectangle { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::position_set;
    use crate::platform::ScreenRectangle;
    use windows::Win32::UI::Shell::{ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1520, bottom: 823 };
    const QUIET: (u32, u32) = (4, 4);

    fn alone(band: ScreenRectangle, work_area: ScreenRectangle) -> bool {
        position_set(ABE_BOTTOM, band, &[], (SCREEN, work_area), QUIET)
    }

    #[test]
    fn a_position_is_set_only_when_the_work_area_stops_exactly_at_the_band() {
        let band = rect(0, 775, 1520, 823);
        assert!(alone(band, rect(0, 0, 1520, 775)));
        assert!(!alone(band, rect(0, 0, 1520, 823)), "no reservation at all");
        assert!(!alone(band, rect(0, 0, 1520, 727)), "a stale reservation stopping short of the band");
    }

    #[test]
    fn a_stacked_band_counts_the_innermost_of_hexways_bands() {
        let (outer, inner) = (rect(0, 775, 1520, 823), rect(0, 727, 1520, 775));
        let work_area = rect(0, 0, 1520, 727);
        assert!(position_set(ABE_BOTTOM, outer, &[inner], (SCREEN, work_area), QUIET));
        assert!(position_set(ABE_BOTTOM, inner, &[outer], (SCREEN, work_area), QUIET));
        assert!(!position_set(ABE_BOTTOM, outer, &[inner], (SCREEN, rect(0, 0, 1520, 679)), QUIET), "short of both");
    }

    #[test]
    fn only_a_change_heard_during_this_send_is_proof() {
        let band = rect(0, 775, 1520, 823);
        let none = rect(0, 0, 1520, 823);
        assert!(position_set(ABE_BOTTOM, band, &[], (SCREEN, none), (4, 5)), "heard during the send");
        assert!(!position_set(ABE_BOTTOM, band, &[], (SCREEN, none), (5, 5)), "a stale count heard before it");
    }

    #[test]
    fn each_edge_is_checked_on_its_own_side() {
        let screen = rect(0, 0, 1920, 1080);
        let set = |edge, band, work_area| position_set(edge, band, &[], (screen, work_area), QUIET);
        assert!(set(ABE_TOP, rect(0, 0, 1920, 48), rect(0, 48, 1920, 1080)));
        assert!(!set(ABE_TOP, rect(0, 0, 1920, 48), rect(0, 96, 1920, 1080)));
        assert!(set(ABE_LEFT, rect(0, 0, 56, 1080), rect(56, 0, 1920, 1080)));
        assert!(!set(ABE_LEFT, rect(0, 0, 56, 1080), screen));
        assert!(set(ABE_RIGHT, rect(1864, 0, 1920, 1080), rect(0, 0, 1864, 1080)));
        assert!(!set(ABE_RIGHT, rect(1864, 0, 1920, 1080), rect(0, 0, 1816, 1080)));
        assert!(!set(7, rect(0, 0, 10, 10), rect(0, 0, 0, 0)), "an unknown edge");
    }
}
