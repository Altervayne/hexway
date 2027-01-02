//! What is in front on one screen, read for the fullscreen rule from the
//! z-order, top first, never from the focus. Windows that do not show,
//! Hexway's, the shell's, windows that do not reach the screen, click-through
//! overlays, screen-sized ones that never take the focus, top-most windows
//! short of the screen and windows with no taskbar button are passed over: a
//! fullscreen app's own control strip, a game's overlay and a
//! picture-in-picture keep the bar aside, while a second normal
//! window over the app brings it back. The first window left decides: it
//! covers the screen, or its app marked it fullscreen, or the screen is open.
//! A window with a caption covers the screen only by its client area: a
//! maximized or snapped window filling a screen whose work area is the whole
//! screen is no fullscreen app. The rule is a pure function over the facts;
//! only the reader touches Win32, and none of its reads sends anything to a
//! window.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, IsIconic, IsWindowVisible, IsZoomed,
    WS_CAPTION, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

// -- Crate Imports --
use super::bar_band_reading::{has_topmost_style, shows, stands_above_band};
use super::foreign::{
    class_of, is_cloaked, is_tracked, outer_rect, overlaps, read_traits, top_level_handles, visible_rect,
};
use super::fullscreen::covers;
use super::monitor::ScreenRectangle;

/// The classes of Explorer's own taskbars.
const TRAY_CLASSES: &[&str] = &["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// What the rule reads of one top-level window.
#[derive(Clone, Copy, Debug)]
pub(super) struct ZFacts {
    /// Visible, not minimized and not cloaked. A window that does not show
    /// is read no further.
    pub(super) shown: bool,
    pub(super) ours: bool,
    /// The desktop, Explorer's taskbars, or a shell surface standing above
    /// the top-most band.
    pub(super) shell: bool,
    pub(super) topmost: bool,
    /// Layered and transparent to the pointer, as game overlays and frame
    /// counters are.
    pub(super) click_through: bool,
    /// Never given the focus by a click, as an overlay waiting unseen over
    /// the whole desktop is (NVIDIA's); no app a person is in.
    pub(super) never_active: bool,
    /// It gets a taskbar button by the window list's rule.
    pub(super) listed: bool,
    /// Marked fullscreen by its app.
    pub(super) marked: bool,
    /// The frame DWM draws, without the invisible resize borders.
    pub(super) visible: ScreenRectangle,
    /// The rectangle the window manager keeps, borders included.
    pub(super) outer: ScreenRectangle,
    /// The client area on the screen; the outer rectangle when it cannot be
    /// read.
    pub(super) client: ScreenRectangle,
    pub(super) captioned: bool,
}

impl ZFacts {
    /// Whether the window covers `screen`: by its client area when it has a
    /// caption, by its outer rectangle otherwise.
    fn covers(&self, screen: ScreenRectangle) -> bool {
        covers(if self.captioned { self.client } else { self.outer }, screen)
    }

    /// Whether the window, in front on `screen`, may be an app in exclusive
    /// fullscreen: another program's, over the whole screen, neither the
    /// desktop nor a `maximized` window with its caption. A borderless one
    /// cannot be told from it.
    fn may_be_exclusive(&self, maximized: bool, screen: ScreenRectangle) -> bool {
        self.shown && !self.ours && !self.shell && !(self.captioned && maximized) && self.covers(screen)
    }
}

/// What is in front on one screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScreenFront {
    /// A window covers the screen.
    Covered,
    /// A window its app marked fullscreen is in front.
    Marked,
    Open,
}

impl ScreenFront {
    /// Whether a fullscreen app holds the screen.
    pub(super) fn is_held(self) -> bool {
        self != ScreenFront::Open
    }
}

/// What is in front on `screen`, from `windows` in z-order, top first. Only
/// the windows up to the first that decides are taken from the iterator.
pub(super) fn screen_front(windows: impl IntoIterator<Item = ZFacts>, screen: ScreenRectangle) -> ScreenFront {
    for window in windows {
        if !window.shown || window.ours || window.shell {
            continue;
        }
        // The visible frame, so a window's invisible borders reaching over
        // from the next screen do not count here.
        if !overlaps(window.visible, screen) || window.click_through {
            continue;
        }
        if window.marked {
            return ScreenFront::Marked;
        }
        if window.never_active && !window.listed {
            continue;
        }
        if window.covers(screen) {
            return ScreenFront::Covered;
        }
        // A top-most window short of the screen shares the band with the
        // bar; a window with no button is a helper of the app below it.
        if window.topmost || !window.listed {
            continue;
        }
        return ScreenFront::Open;
    }
    ScreenFront::Open
}

/// What is in front on the screen `monitor`, read from one snapshot of the
/// z-order; `marked` holds the windows their apps marked fullscreen. Open
/// when the screen cannot be read.
pub(super) fn read_screen_front(monitor: HMONITOR, marked: &[isize]) -> ScreenFront {
    let Some(screen) = monitor_rectangle(monitor) else {
        return ScreenFront::Open;
    };
    let handles = top_level_handles();
    screen_front(handles.into_iter().map(|bits| read_z(bits, marked)), screen)
}

/// Whether the window in front is a fullscreen app's, so may be one in
/// exclusive fullscreen, by its place and its frame alone: nothing is asked of
/// the shell.
pub(super) fn front_may_be_exclusive() -> bool {
    // SAFETY: plain queries of the window in front; the nearest-monitor flag
    // always yields a monitor, and no window reads as not maximized.
    let (front, maximized, monitor) = unsafe {
        let front = GetForegroundWindow();
        (front, IsZoomed(front).as_bool(), MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST))
    };
    let screen = monitor_rectangle(monitor).filter(|_| !front.0.is_null());
    screen.is_some_and(|screen| read_z(front.0 as isize, &[]).may_be_exclusive(maximized, screen))
}

/// The facts of the window with `bits`. One that does not show, or is gone,
/// is read no further.
fn read_z(bits: isize, marked: &[isize]) -> ZFacts {
    let window = HWND(bits as *mut core::ffi::c_void);
    // SAFETY: plain reads of any process's window; a handle that names no
    // window reads as hidden.
    let (visible, minimized) = unsafe { (IsWindowVisible(window).as_bool(), IsIconic(window).as_bool()) };
    let outer = outer_rect(window).filter(|_| shows(visible, minimized, || is_cloaked(window)));
    let Some(outer) = outer else {
        let nowhere = ScreenRectangle { left: 0, top: 0, right: 0, bottom: 0 };
        return ZFacts {
            shown: false,
            ours: false,
            shell: false,
            topmost: false,
            click_through: false,
            never_active: false,
            listed: false,
            marked: false,
            visible: nowhere,
            outer: nowhere,
            client: nowhere,
            captioned: false,
        };
    };
    let traits = read_traits(window);
    let class = class_of(window);
    // SAFETY: plain reads of the window's styles.
    let (styles, extended) = unsafe {
        (GetWindowLongPtrW(window, GWL_STYLE) as u32, GetWindowLongPtrW(window, GWL_EXSTYLE) as u32)
    };
    let click_through = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    ZFacts {
        shown: true,
        ours: traits.is_ours,
        // Only the shell's own classes: one learned above the band during
        // the run may be an app's window.
        shell: traits.is_shell || TRAY_CLASSES.contains(&class.as_str()) || stands_above_band(&class, &[]),
        topmost: has_topmost_style(window),
        click_through: extended & click_through == click_through,
        never_active: traits.no_activate,
        listed: is_tracked(traits),
        marked: marked.contains(&bits),
        visible: visible_rect(window).unwrap_or(outer),
        outer,
        client: client_rect(window).unwrap_or(outer),
        captioned: styles & WS_CAPTION.0 == WS_CAPTION.0,
    }
}

/// The client area of `window` on the screen, or `None` when it cannot be
/// read.
fn client_rect(window: HWND) -> Option<ScreenRectangle> {
    let mut client = RECT::default();
    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: plain reads of the window manager's data for any window, into
    // the locals.
    let read = unsafe { GetClientRect(window, &mut client).is_ok() && ClientToScreen(window, &mut origin).as_bool() };
    read.then(|| ScreenRectangle {
        left: origin.x,
        top: origin.y,
        right: origin.x + client.right,
        bottom: origin.y + client.bottom,
    })
}

/// The whole rectangle of `monitor`, or `None` when it cannot be read.
fn monitor_rectangle(monitor: HMONITOR) -> Option<ScreenRectangle> {
    let mut information = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `information` is correctly sized for the call.
    if !unsafe { GetMonitorInfoW(monitor, &mut information) }.as_bool() {
        return None;
    }
    let screen = information.rcMonitor;
    Some(ScreenRectangle {
        left: screen.left,
        top: screen.top,
        right: screen.right,
        bottom: screen.bottom,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ScreenFront, ZFacts, screen_front};
    use crate::platform::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    fn screen_a() -> ScreenRectangle {
        rect(0, 0, 1920, 1080)
    }

    fn screen_b() -> ScreenRectangle {
        rect(1920, 0, 3840, 1080)
    }

    /// A shown, listed, ordinary window with `frame` as both rectangles.
    fn window(frame: ScreenRectangle) -> ZFacts {
        ZFacts {
            shown: true,
            ours: false,
            shell: false,
            topmost: false,
            click_through: false,
            never_active: false,
            listed: true,
            marked: false,
            visible: frame,
            outer: frame,
            client: frame,
            captioned: false,
        }
    }

    /// A captioned window filling `frame`, its caption and borders inside.
    fn captioned(frame: ScreenRectangle) -> ZFacts {
        let client = rect(frame.left + 8, frame.top + 31, frame.right - 8, frame.bottom - 8);
        ZFacts { captioned: true, client, ..window(frame) }
    }

    /// A borderless window filling screen A.
    fn game() -> ZFacts {
        window(screen_a())
    }

    fn browser_on_b() -> ZFacts {
        window(rect(2100, 100, 3500, 900))
    }

    fn front(windows: &[ZFacts], screen: ScreenRectangle) -> ScreenFront {
        screen_front(windows.iter().copied(), screen)
    }

    #[test]
    fn the_focus_on_another_screen_leaves_the_fullscreen_screen_held() {
        let order = [browser_on_b(), game()];
        assert_eq!(front(&order, screen_a()), ScreenFront::Covered);
        assert_eq!(front(&order, screen_b()), ScreenFront::Open);
    }

    #[test]
    fn a_helper_with_no_button_keeps_the_app_below_it_in_front() {
        let strip = ZFacts { listed: false, ..window(rect(400, 900, 1500, 1000)) };
        assert_eq!(front(&[strip, game()], screen_a()), ScreenFront::Covered, "a player's control strip");
        let second_window = window(rect(200, 200, 1200, 800));
        assert_eq!(front(&[second_window, game()], screen_a()), ScreenFront::Open, "a second browser window");
    }

    #[test]
    fn top_most_windows_short_of_the_screen_and_click_through_overlays_are_passed_over() {
        let task_manager = ZFacts { topmost: true, ..window(rect(1300, 600, 1900, 1060)) };
        assert_eq!(front(&[task_manager, game()], screen_a()), ScreenFront::Covered);
        let topmost_game = ZFacts { topmost: true, ..game() };
        assert_eq!(front(&[topmost_game, window(rect(0, 0, 800, 600))], screen_a()), ScreenFront::Covered);
        let overlay = ZFacts { click_through: true, topmost: true, listed: false, ..game() };
        assert_eq!(front(&[overlay, window(rect(100, 100, 900, 700))], screen_a()), ScreenFront::Open);
        assert_eq!(front(&[overlay, game()], screen_a()), ScreenFront::Covered);
    }

    #[test]
    fn an_unseen_overlay_over_the_bare_desktop_leaves_the_screen_open_and_a_game_under_it_held() {
        // NVIDIA's, as read on a PC with nothing but the desktop in front.
        let overlay = ZFacts { never_active: true, listed: false, ..game() };
        let desktop = ZFacts { shell: true, listed: false, ..game() };
        assert_eq!(front(&[overlay, desktop], screen_a()), ScreenFront::Open);
        assert_eq!(front(&[overlay, game()], screen_a()), ScreenFront::Covered);
        let kiosk = ZFacts { never_active: true, ..game() };
        assert_eq!(front(&[kiosk], screen_a()), ScreenFront::Covered, "one with a taskbar button is an app");
        let marked = ZFacts { marked: true, ..overlay };
        assert_eq!(front(&[marked], screen_a()), ScreenFront::Marked, "its app said so");
    }

    #[test]
    fn only_an_app_over_its_whole_screen_may_be_exclusive_and_no_desktop_or_maximized_window() {
        let may_be = |window: ZFacts, maximized| window.may_be_exclusive(maximized, screen_a());
        assert!(may_be(game(), false) && may_be(game(), true), "a game, or a borderless app");
        assert!(!may_be(ZFacts { shell: true, ..game() }, false), "the desktop, behind its icons too");
        // A screen with no bar: a caption drawn by the app leaves the whole
        // window to its client area.
        let browser = ZFacts { captioned: true, ..game() };
        assert!(!may_be(browser, true), "maximized");
        assert!(may_be(browser, false), "a game that keeps the style of a caption");
        assert!(!may_be(captioned(screen_a()), false), "its caption shows");
        assert!(!may_be(ZFacts { ours: true, ..game() }, false), "Hexway's overlay");
        assert!(!may_be(ZFacts { shown: false, ..game() }, false));
        assert!(!may_be(browser_on_b(), false));
    }

    #[test]
    fn hidden_windows_and_the_desktop_never_hold_a_screen() {
        let below = window(rect(100, 100, 900, 700));
        let minimized_or_cloaked = ZFacts { shown: false, ..game() };
        assert_eq!(front(&[minimized_or_cloaked, below], screen_a()), ScreenFront::Open);
        let desktop = ZFacts { shell: true, listed: false, ..window(rect(0, 0, 3840, 1080)) };
        assert_eq!(front(&[desktop], screen_a()), ScreenFront::Open);
        assert_eq!(front(&[], screen_a()), ScreenFront::Open);
    }

    #[test]
    fn a_captioned_window_covers_only_by_its_client_area_and_a_short_borderless_one_never() {
        // Maximized on a screen whose work area is the whole screen.
        let maximized = captioned(rect(-8, -8, 1928, 1088));
        assert_eq!(front(&[maximized, game()], screen_a()), ScreenFront::Open);
        // Placed, not maximized, to fill the same work area.
        let filling = captioned(screen_a());
        assert_eq!(front(&[filling, game()], screen_a()), ScreenFront::Open);
        let caption_style_fullscreen = ZFacts { client: screen_a(), ..captioned(rect(-8, -31, 1928, 1088)) };
        assert_eq!(front(&[caption_style_fullscreen], screen_a()), ScreenFront::Covered);
        let borderless = ZFacts { captioned: false, ..maximized };
        assert_eq!(front(&[borderless], screen_a()), ScreenFront::Covered);
        let short_borderless = window(rect(0, 0, 1920, 1040));
        assert_eq!(front(&[short_borderless, game()], screen_a()), ScreenFront::Open);
    }

    #[test]
    fn hexway_s_windows_and_borders_from_the_next_screen_are_passed_over() {
        let hexway = ZFacts { ours: true, ..game() };
        assert_eq!(front(&[hexway, game()], screen_a()), ScreenFront::Covered);
        assert_eq!(front(&[hexway], screen_a()), ScreenFront::Open);
        let poking = ZFacts { outer: rect(1912, 0, 3000, 900), ..window(rect(1920, 0, 3000, 900)) };
        assert_eq!(front(&[poking, game()], screen_a()), ScreenFront::Covered);
        assert_eq!(front(&[poking], screen_a()), ScreenFront::Open);
    }

    #[test]
    fn a_window_spanning_both_screens_and_two_games_hold_both_screens() {
        let spanning = window(rect(0, 0, 3840, 1080));
        assert_eq!(front(&[spanning], screen_a()), ScreenFront::Covered);
        assert_eq!(front(&[spanning], screen_b()), ScreenFront::Covered);
        let order = [game(), window(screen_b())];
        assert_eq!(front(&order, screen_a()), ScreenFront::Covered);
        assert_eq!(front(&order, screen_b()), ScreenFront::Covered);
    }

    #[test]
    fn a_marked_window_holds_its_screen_only_while_first_there() {
        let marked = ZFacts { marked: true, ..window(rect(200, 200, 1000, 800)) };
        assert_eq!(front(&[marked], screen_a()), ScreenFront::Marked);
        assert_eq!(front(&[marked], screen_b()), ScreenFront::Open);
        assert_eq!(front(&[window(rect(100, 100, 900, 700)), marked], screen_a()), ScreenFront::Open);
        assert!(ScreenFront::Marked.is_held() && ScreenFront::Covered.is_held() && !ScreenFront::Open.is_held());
    }

    #[test]
    fn a_game_reaching_full_size_late_holds_its_screen_at_the_second_look() {
        let activated = window(rect(320, 180, 1600, 900));
        assert_eq!(front(&[activated], screen_a()), ScreenFront::Open, "decided at its activation");
        assert_eq!(front(&[game()], screen_a()), ScreenFront::Covered, "decided again once it fills the screen");
    }

    #[test]
    fn each_bar_decides_from_its_own_screen_whatever_is_in_front_elsewhere() {
        use crate::platform::fullscreen::steps_aside;
        let game_without_button = ZFacts { listed: false, ..game() };
        assert_eq!(front(&[game_without_button], screen_a()), ScreenFront::Covered);
        let start_on_b = ZFacts { ours: true, listed: false, ..window(rect(1920, 500, 2600, 1080)) };
        let order = [start_on_b, browser_on_b(), game_without_button];
        let aside = |screen, hexway_here| steps_aside(front(&order, screen).is_held(), hexway_here);
        assert!(aside(screen_a(), false), "bar A over the game, Start and the focus on B");
        assert!(!aside(screen_b(), true), "bar B under Start");
        assert!(!aside(screen_a(), true), "Start opened from bar A over the game");
    }

    #[test]
    fn the_walk_stops_at_the_window_that_decides() {
        let read = std::cell::Cell::new(0);
        let order = [game(), window(rect(0, 0, 10, 10)), window(rect(0, 0, 10, 10))];
        let counted = order.iter().map(|facts| {
            read.set(read.get() + 1);
            *facts
        });
        assert_eq!(screen_front(counted, screen_a()), ScreenFront::Covered);
        assert_eq!(read.get(), 1);
    }
}
