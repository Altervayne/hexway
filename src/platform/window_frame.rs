//! The frame of a window whose caption Hexway draws itself, the settings
//! window's and the installer's. The caption sits inside the client area,
//! the way Windows Terminal does it: the system frame stays on the left,
//! right and bottom, so DWM keeps the shadow, the border, the rounded corners
//! and the resize borders outside the visible edge, and only the caption is
//! taken out (`WM_NCCALCSIZE`). The hit test answers the caption, its buttons
//! and the top resize band from a map the app hands down after each layout;
//! the maximize cell answers as the maximize button, which is what makes
//! Windows 11 offer its snap layouts there. A maximized window overhangs its
//! screen by the frame, so its client starts that much lower. A window kept
//! at one size answers its borders as borders, never as resize handles.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetClientRect, HTBORDER, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON,
    HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsZoomed, MINMAXINFO, NCCALCSIZE_PARAMS, SC_KEYMENU, SM_CXFRAME,
    SM_CXPADDEDBORDER, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST,
    WM_SYSCOMMAND, WM_WINDOWPOSCHANGED,
};

// -- Crate Imports --
use super::foreign::{note_own_drag, note_own_window_placed};
use super::monitor::ScreenRectangle;
use super::input::navigation_buttons::handle_navigation_message;
use super::nonclient_mouse::handle_nonclient_mouse;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;
use super::window_state::window_state_mut;

// ###############
// # Caption map #
// ###############

/// A button of the settings window's caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionButton {
    Minimize,
    Maximize,
    Close,
}

/// Where the caption's parts sit, in physical client pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptionHitMap {
    /// The caption's bottom edge.
    pub caption_bottom: i32,
    /// How far down from the top the restored window resizes.
    pub resize_band: i32,
    pub buttons: Vec<(CaptionButton, ScreenRectangle)>,
    /// Controls drawn in the caption, which take clicks rather than drag.
    pub controls: Vec<ScreenRectangle>,
}

fn holds(rectangle: &ScreenRectangle, x: i32, y: i32) -> bool {
    x >= rectangle.left && x < rectangle.right && y >= rectangle.top && y < rectangle.bottom
}

/// What `WM_NCHITTEST` answers for a client point: the top resize band (with
/// its corners) while restored, a caption button, a caption control, the
/// caption, or the client.
pub(super) fn caption_hit(
    map: &CaptionHitMap,
    x: i32,
    y: i32,
    client_width: i32,
    maximized: bool,
) -> u32 {
    if !maximized && y < map.resize_band {
        let corner = map.resize_band * 2;
        return if x < corner {
            HTTOPLEFT
        } else if x >= client_width - corner {
            HTTOPRIGHT
        } else {
            HTTOP
        };
    }
    if let Some((button, _)) = map.buttons.iter().find(|(_, area)| holds(area, x, y)) {
        return match button {
            CaptionButton::Minimize => HTMINBUTTON,
            CaptionButton::Maximize => HTMAXBUTTON,
            CaptionButton::Close => HTCLOSE,
        };
    }
    if map.controls.iter().any(|area| holds(area, x, y)) || y >= map.caption_bottom {
        return HTCLIENT;
    }
    HTCAPTION
}

/// The caption button a hit-test code names.
pub(super) fn button_of_hit(code: u32) -> Option<CaptionButton> {
    match code {
        HTMINBUTTON => Some(CaptionButton::Minimize),
        HTMAXBUTTON => Some(CaptionButton::Maximize),
        HTCLOSE => Some(CaptionButton::Close),
        _ => None,
    }
}

// ############
// # Messages #
// ############

/// Answer a message the settings window handles itself, or `None` to leave
/// it to the other arms.
pub(super) fn handle_settings_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if let Some(result) = handle_nonclient_mouse(window, message, wparam, lparam)
        .or_else(|| handle_navigation_message(window, message, wparam, lparam))
    {
        return Some(result);
    }
    match message {
        WM_NCCALCSIZE if wparam.0 != 0 => {
            // SAFETY: with a true `wparam`, `lparam` points to the window's
            // NCCALCSIZE_PARAMS for the duration of the message.
            let parameters = unsafe { &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS) };
            let top = parameters.rgrc[0].top;
            // SAFETY: default processing computes the standard client area.
            unsafe { DefWindowProcW(window, message, wparam, lparam) };
            // SAFETY: a valid window owned by this thread.
            let maximized = unsafe { IsZoomed(window) }.as_bool();
            let inset = if maximized {
                frame_thickness(window)
            } else {
                0
            };
            parameters.rgrc[0].top = top + inset;
            Some(LRESULT(0))
        }
        WM_NCHITTEST => Some(hit_test(window, message, wparam, lparam)),
        WM_ENTERSIZEMOVE => {
            note_own_drag(true);
            None
        }
        WM_EXITSIZEMOVE => {
            note_own_drag(false);
            note_system_event(SystemEvent::SettingsMoved);
            None
        }
        // Maximized, snapped, minimized, shown or gone, without a drag.
        WM_WINDOWPOSCHANGED => {
            note_own_window_placed(window);
            None
        }
        WM_NCDESTROY => {
            note_own_drag(false);
            None
        }
        WM_GETMINMAXINFO => {
            let state = window_state_mut(window)?;
            let (minimum, fixed) = (state.minimum_size?, state.fixed_size);
            // SAFETY: `lparam` points to the window's MINMAXINFO for the message.
            let information = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            // SAFETY: a valid window owned by this thread.
            let dpi = unsafe { GetDpiForWindow(window) };
            let scaled = |dips: u32| (u64::from(dips) * u64::from(dpi) / 96) as i32;
            let frame = frame_thickness(window);
            let smallest = (scaled(minimum.0) + frame * 2, scaled(minimum.1) + frame);
            let area = WindowHandle::from_raw(window).monitor_work_area().filter(|_| !fixed);
            (information.ptMinTrackSize.x, information.ptMinTrackSize.y) = smallest_on(smallest, area);
            if fixed {
                information.ptMaxTrackSize = information.ptMinTrackSize;
                information.ptMaxSize = information.ptMinTrackSize;
            }
            Some(LRESULT(0))
        }
        // Alt+Space opens the window menu, as on any app window; Alt alone
        // still enters nothing.
        WM_SYSCOMMAND if opens_window_menu(wparam.0, lparam.0) => {
            // SAFETY: default processing opens the system menu.
            Some(unsafe { DefWindowProcW(window, message, wparam, lparam) })
        }
        _ => None,
    }
}

/// The smallest a window may be sized to: `smallest`, or what a smaller work
/// area `area` leaves, which no window is forced past.
fn smallest_on(smallest: (i32, i32), area: Option<ScreenRectangle>) -> (i32, i32) {
    area.map_or(smallest, |area| (smallest.0.min(area.width()), smallest.1.min(area.height())))
}

/// Whether a system command is Alt+Space's window menu: the key menu with
/// Space. Alt alone and Alt with a letter open nothing.
fn opens_window_menu(wparam: usize, lparam: isize) -> bool {
    (wparam & 0xFFF0) as u32 == SC_KEYMENU && lparam == 0x20
}

/// The hit test: the system answers the side and bottom borders; inside the
/// client, the caption map decides.
fn hit_test(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: default processing answers the borders the system frame keeps.
    let default = unsafe { DefWindowProcW(window, message, wparam, lparam) };
    let fixed = window_state_mut(window).is_some_and(|state| state.fixed_size);
    if fixed && is_sizing_border(default.0 as u32) {
        return LRESULT(HTBORDER as isize);
    }
    if default.0 as u32 != HTCLIENT {
        return default;
    }
    let Some(map) = window_state_mut(window).and_then(|state| state.caption.as_ref()) else {
        return default;
    };
    let mut point = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    let mut client = RECT::default();
    // SAFETY: a valid window owned by this thread; both out-params are ours.
    let maximized = unsafe {
        let _ = ScreenToClient(window, &mut point);
        let _ = GetClientRect(window, &mut client);
        IsZoomed(window).as_bool()
    };
    LRESULT(caption_hit(map, point.x, point.y, client.right, maximized) as isize)
}

/// Whether a hit-test code is one of the borders that resize a window.
fn is_sizing_border(code: u32) -> bool {
    (HTLEFT..=HTBOTTOMRIGHT).contains(&code)
}

/// The resize frame's thickness at the window's scale.
fn frame_thickness(window: HWND) -> i32 {
    // SAFETY: a query on a valid window.
    frame_thickness_at(unsafe { GetDpiForWindow(window) })
}

/// The resize frame's thickness at `dpi`.
pub(super) fn frame_thickness_at(dpi: u32) -> i32 {
    // SAFETY: two system metric queries.
    unsafe {
        GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptionButton, CaptionHitMap, caption_hit, is_sizing_border, opens_window_menu, smallest_on};
    use crate::platform::monitor::ScreenRectangle;
    use windows::Win32::UI::WindowsAndMessaging::{
        HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
        SC_CLOSE, SC_KEYMENU,
    };

    #[test]
    fn a_window_s_smallest_size_gives_way_to_a_smaller_work_area() {
        // 720 by 520 at 150 % on a screen of 1366 by 768.
        let smallest = (1080, 780);
        let area = |width, height| Some(ScreenRectangle { left: -100, top: 40, right: width - 100, bottom: height + 40 });
        assert_eq!(smallest_on(smallest, area(1366, 720)), (1080, 720));
        assert_eq!(smallest_on(smallest, area(1024, 720)), (1024, 720));
        assert_eq!(smallest_on(smallest, area(1920, 1040)), smallest);
        assert_eq!(smallest_on(smallest, None), smallest);
    }

    fn map() -> CaptionHitMap {
        let cell = |left| ScreenRectangle {
            left,
            top: 0,
            right: left + 46,
            bottom: 40,
        };
        CaptionHitMap {
            caption_bottom: 40,
            resize_band: 4,
            buttons: vec![
                (CaptionButton::Minimize, cell(822)),
                (CaptionButton::Maximize, cell(868)),
                (CaptionButton::Close, cell(914)),
            ],
            controls: vec![ScreenRectangle {
                left: 200,
                top: 10,
                right: 300,
                bottom: 30,
            }],
        }
    }

    #[test]
    fn the_top_band_resizes_only_while_restored() {
        assert_eq!(caption_hit(&map(), 400, 2, 960, false), HTTOP);
        assert_eq!(caption_hit(&map(), 3, 2, 960, false), HTTOPLEFT);
        assert_eq!(caption_hit(&map(), 958, 1, 960, false), HTTOPRIGHT);
        assert_eq!(caption_hit(&map(), 400, 2, 960, true), HTCAPTION);
    }

    #[test]
    fn the_buttons_controls_caption_and_client_each_answer_as_themselves() {
        assert_eq!(caption_hit(&map(), 880, 20, 960, false), HTMAXBUTTON);
        assert_eq!(caption_hit(&map(), 959, 39, 960, true), HTCLOSE);
        assert_eq!(caption_hit(&map(), 250, 20, 960, false), HTCLIENT);
        assert_eq!(caption_hit(&map(), 100, 20, 960, false), HTCAPTION);
        assert_eq!(caption_hit(&map(), 100, 40, 960, false), HTCLIENT);
    }

    #[test]
    fn the_corners_are_twice_the_band_and_cells_end_before_their_right_edge() {
        assert_eq!(caption_hit(&map(), 7, 2, 960, false), HTTOPLEFT);
        assert_eq!(caption_hit(&map(), 8, 2, 960, false), HTTOP);
        assert_eq!(caption_hit(&map(), 952, 2, 960, false), HTTOPRIGHT);
        assert_eq!(caption_hit(&map(), 951, 2, 960, false), HTTOP);
        assert_eq!(caption_hit(&map(), 400, 4, 960, false), HTCAPTION);
        assert_eq!(caption_hit(&map(), 867, 20, 960, false), HTMINBUTTON);
        assert_eq!(caption_hit(&map(), 868, 20, 960, false), HTMAXBUTTON);
        assert_eq!(caption_hit(&map(), 914, 20, 960, false), HTCLOSE);
        assert_eq!(caption_hit(&map(), 300, 20, 960, false), HTCAPTION);
        assert_eq!(caption_hit(&map(), 914, 40, 960, false), HTCLIENT);
    }

    #[test]
    fn every_resizing_border_is_one_and_the_caption_is_not() {
        for code in [HTTOP, HTTOPLEFT, HTTOPRIGHT, 10, 11, 15, 16, 17] {
            assert!(is_sizing_border(code), "{code}");
        }
        for code in [HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, 18] {
            assert!(!is_sizing_border(code), "{code}");
        }
    }

    #[test]
    fn only_alt_space_opens_the_window_menu() {
        let key_menu = SC_KEYMENU as usize;
        assert!(opens_window_menu(key_menu, 0x20));
        assert!(!opens_window_menu(key_menu, 0));
        assert!(!opens_window_menu(key_menu, i32::from(b'f') as isize));
        assert!(!opens_window_menu(SC_CLOSE as usize, 0x20));
    }
}
