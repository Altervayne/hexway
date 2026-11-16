//! The windows of the Windows taskbar on one screen, read now: for the take's
//! wait for Explorer to release the taskbar's strip, and for the look at a
//! bar pushed off its edge while the taskbar is held. Each window comes with
//! its class, its process, whether it shows, its rectangle, the edge it sits
//! on, how far into the screen it reaches hidden or not, and how far in the
//! screen's work area starts on that edge; and whether Explorer has let a
//! window's strip go, which the shell's answer to a query of a bar of
//! Hexway's on that edge tells best. Every rectangle is in physical
//! pixels: the process is per-monitor-v2 aware, so `GetWindowRect` and the
//! monitor's work area share units across screens of different scales.

// -- Windows Imports --
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible};

// -- Crate Imports --
use super::windows_taskbar::{SLIVER, depth_into, taskbar_edge, windows_taskbar_windows};
use crate::config::DockEdge;
use crate::platform::appbar_negotiation::BandReading;
use crate::platform::foreign::class_of;
use crate::platform::monitor::{ScreenRectangle, enumerate_monitors};

/// A window of the Windows taskbar on one screen, as read now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarWindowFacts {
    /// The window's handle bits, to show it or find it again.
    pub window: isize,
    pub class: String,
    pub process: u32,
    pub visible: bool,
    pub rect: ScreenRectangle,
    pub edge: DockEdge,
    /// How far into the screen the window reaches, shown or hidden.
    pub depth: i32,
    /// How far in from `edge` the screen's work area starts.
    pub work_depth: i32,
}

impl TaskbarWindowFacts {
    /// Whether the window, on the screen `monitor`, still holds its strip:
    /// it shows, reaches further in than an auto-hidden sliver, and Explorer
    /// has not let the strip go. `bands` are Hexway's bars' bands as read
    /// now.
    pub fn holds_strip(&self, monitor: ScreenRectangle, bands: &[BandReading]) -> bool {
        self.visible && !self.slid() && !self.strip_released(monitor, bands)
    }

    /// Whether Explorer has let the window's strip go, on the screen
    /// `monitor`. With a bar of Hexway's on its edge there, `bands` say it:
    /// the shell grants one of them its band flush with the edge again. A
    /// bar's query leaves its own band out, so it sees past a bar still
    /// standing on the strip, which the work area cannot; a bar stacked on
    /// another of Hexway's is never flush, so one is enough. With none, the
    /// work area no longer leaves the strip out.
    pub fn strip_released(&self, monitor: ScreenRectangle, bands: &[BandReading]) -> bool {
        let mut ours = bands.iter().filter(|band| band.edge == self.edge && within(band.desired, monitor)).peekable();
        if ours.peek().is_none() {
            return self.work_depth < self.depth;
        }
        ours.any(|band| band.queried == band.desired)
    }

    /// Whether the window reaches no further than an auto-hidden sliver.
    pub fn slid(&self) -> bool {
        self.depth <= SLIVER
    }
}

/// Whether the centre of `rect` lies on the screen `monitor`.
fn within(rect: ScreenRectangle, monitor: ScreenRectangle) -> bool {
    let (x, y) = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
    (monitor.left..monitor.right).contains(&x) && (monitor.top..monitor.bottom).contains(&y)
}

/// Every window of the Windows taskbar that sits on an edge of the screen
/// `monitor`, its work area being `work_area`.
pub fn taskbar_windows_on(monitor: ScreenRectangle, work_area: ScreenRectangle) -> Vec<TaskbarWindowFacts> {
    let mut found = Vec::new();
    for (window, process) in windows_taskbar_windows() {
        let mut rect = RECT::default();
        // SAFETY: a window the system just named, and an out rectangle.
        if unsafe { GetWindowRect(window, &mut rect) }.is_err() {
            continue;
        }
        let rect = ScreenRectangle { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        let Some(edge) = taskbar_edge(rect, monitor) else {
            continue;
        };
        found.push(TaskbarWindowFacts {
            window: window.0 as isize,
            class: class_of(window),
            process,
            // SAFETY: asks whether a window the system just named is visible.
            visible: unsafe { IsWindowVisible(window) }.as_bool(),
            rect,
            edge,
            depth: depth_into(rect, monitor, edge),
            work_depth: work_depth(edge, monitor, work_area),
        });
    }
    found
}

/// Whether a window of the Windows taskbar on any screen still holds its
/// strip, Hexway's bars' bands being `bands` as read now.
pub(super) fn taskbar_strip_held(bands: &[BandReading]) -> bool {
    let Ok(monitors) = enumerate_monitors() else {
        return false;
    };
    monitors.iter().any(|monitor| {
        let taskbars = taskbar_windows_on(monitor.bounds, monitor.work_area);
        taskbars.iter().any(|taskbar| taskbar.holds_strip(monitor.bounds, bands))
    })
}

/// How far in from the edge `edge` of `monitor` the work area `work_area`
/// starts.
fn work_depth(edge: DockEdge, monitor: ScreenRectangle, work_area: ScreenRectangle) -> i32 {
    match edge {
        DockEdge::Bottom => monitor.bottom - work_area.bottom,
        DockEdge::Top => work_area.top - monitor.top,
        DockEdge::Left => work_area.left - monitor.left,
        DockEdge::Right => monitor.right - work_area.right,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TaskbarWindowFacts, work_depth};
    use crate::config::DockEdge;
    use crate::platform::{BandReading, ScreenRectangle};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn facts(visible: bool, depth: i32, work_depth: i32) -> TaskbarWindowFacts {
        TaskbarWindowFacts {
            window: 7,
            class: "Shell_SecondaryTrayWnd".to_owned(),
            process: 40,
            visible,
            rect: rect(0, 1080 - depth, 1920, 1080 - depth + 48),
            edge: DockEdge::Bottom,
            depth,
            work_depth,
        }
    }

    /// A bar of Hexway's on the bottom edge of `SCREEN`, the shell's query
    /// for its flush band answering `queried_bottom` as its bottom.
    fn bar(queried_bottom: i32) -> BandReading {
        BandReading {
            edge: DockEdge::Bottom,
            desired: rect(0, 1032, 1920, 1080),
            queried: rect(0, queried_bottom - 48, 1920, queried_bottom),
            granted: Some(rect(0, 984, 1920, 1032)),
        }
    }

    #[test]
    fn with_no_bar_on_its_edge_a_shown_taskbar_holds_its_strip_until_it_slides_or_the_work_area_takes_it_back() {
        assert!(facts(true, 48, 48).holds_strip(SCREEN, &[]), "docked, its strip left out of the work area");
        assert!(!facts(true, 48, 0).holds_strip(SCREEN, &[]), "the work area reaches the edge");
        assert!(!facts(true, 2, 48).holds_strip(SCREEN, &[]), "slid to its sliver");
        assert!(!facts(false, 48, 48).holds_strip(SCREEN, &[]), "hidden: nothing left to wait for");
        assert!(facts(true, 4, 0).slid() && !facts(true, 5, 0).slid());
        let elsewhere = BandReading { edge: DockEdge::Top, ..bar(1080) };
        assert!(facts(true, 48, 48).holds_strip(SCREEN, &[elsewhere]), "a bar on another edge says nothing");
        let other_screen = BandReading { desired: rect(1920, 1032, 3840, 1080), ..bar(1080) };
        assert!(facts(true, 48, 48).holds_strip(SCREEN, &[other_screen]), "nor one on another screen");
    }

    #[test]
    fn with_a_bar_stacked_on_its_edge_the_shell_s_query_says_the_strip_is_released_before_any_slide() {
        // The work area still leaves 96 px out: the bar stays where it was.
        assert!(facts(true, 48, 96).holds_strip(SCREEN, &[bar(1032)]), "the query is still pushed by the strip");
        assert!(!facts(true, 48, 96).holds_strip(SCREEN, &[bar(1080)]), "flush again: released, not yet slid");
        assert!(facts(true, 48, 96).strip_released(SCREEN, &[bar(1080)]));
        let inner = BandReading { desired: rect(0, 1032, 1920, 1080), ..bar(984) };
        assert!(!facts(true, 48, 144).holds_strip(SCREEN, &[bar(1080), inner]), "one flush bar is enough");
        assert!(facts(true, 48, 144).holds_strip(SCREEN, &[bar(1032), inner]));
    }

    #[test]
    fn the_work_area_is_measured_in_from_each_edge() {
        let screen = rect(1920, 0, 3840, 1080);
        let work = rect(1968, 40, 3800, 1032);
        assert_eq!(work_depth(DockEdge::Bottom, screen, work), 48);
        assert_eq!(work_depth(DockEdge::Top, screen, work), 40);
        assert_eq!(work_depth(DockEdge::Left, screen, work), 48);
        assert_eq!(work_depth(DockEdge::Right, screen, work), 40);
    }
}
