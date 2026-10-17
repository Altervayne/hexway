//! The settings window's frame. Hexway draws its caption inside the client
//! area, the way Windows Terminal does: the system frame stays on the left,
//! right and bottom, so DWM keeps the shadow, the border, the rounded corners
//! and the resize borders outside the visible edge, and only the caption is
//! taken out (`WM_NCCALCSIZE`). The hit test answers the caption, its buttons
//! and the top resize band from a map the app hands down after each layout;
//! the maximize cell answers as the maximize button, which is what makes
//! Windows 11 offer its snap layouts there. A maximized window overhangs its
//! screen by the frame, so its client starts that much lower.

// -- Std Imports --
use core::ffi::c_void;

// -- Windows Imports --
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetClientRect, HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP,
    HTTOPLEFT, HTTOPRIGHT, IsZoomed, MINMAXINFO, NCCALCSIZE_PARAMS, SC_KEYMENU, SM_CXFRAME,
    SM_CXPADDEDBORDER, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCCALCSIZE, WM_NCHITTEST, WM_SYSCOMMAND,
};
use windows::core::BOOL;

// -- Crate Imports --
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
        WM_EXITSIZEMOVE => {
            note_system_event(SystemEvent::SettingsMoved);
            None
        }
        WM_GETMINMAXINFO => {
            let minimum = window_state_mut(window).and_then(|state| state.minimum_size)?;
            // SAFETY: `lparam` points to the window's MINMAXINFO for the message.
            let information = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            // SAFETY: a valid window owned by this thread.
            let dpi = unsafe { GetDpiForWindow(window) };
            let scaled = |dips: u32| (u64::from(dips) * u64::from(dpi) / 96) as i32;
            let frame = frame_thickness(window);
            information.ptMinTrackSize.x = scaled(minimum.0) + frame * 2;
            information.ptMinTrackSize.y = scaled(minimum.1) + frame;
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

// ###########################
// # Settings window handles #
// ###########################

impl WindowHandle {
    /// Hand the window procedure where the caption and its buttons now sit.
    pub fn set_caption_hit_map(self, map: CaptionHitMap) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.caption = Some(map);
        }
    }

    /// The smallest client the person can size the window to, in DIPs.
    pub fn set_minimum_size(self, width: u32, height: u32) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.minimum_size = Some((width, height));
        }
    }

    /// Recompute the frame, so a window created with the system caption
    /// takes Hexway's. Sends a `WM_SIZE` the caller must not count on.
    pub fn refresh_frame(self) {
        // SAFETY: a valid window owned by this thread; nothing moves.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd(),
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Paint the frame DWM draws: dark (the system menu included), its
    /// border in `border` (`0xRRGGBB`), and rounded or square corners. Each
    /// attribute Windows does not know is ignored.
    pub fn set_frame_look(self, border: u32, rounded: bool) {
        let dark = BOOL(1);
        let colour =
            COLORREF(((border & 0xFF) << 16) | (border & 0xFF00) | ((border >> 16) & 0xFF));
        let corners = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        // SAFETY: each call reads a value of the size it names, owned here.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const BOOL as *const c_void,
                size_of::<BOOL>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_BORDER_COLOR,
                &colour as *const COLORREF as *const c_void,
                size_of::<COLORREF>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corners as *const _ as *const c_void,
                size_of::<i32>() as u32,
            );
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptionButton, CaptionHitMap, caption_hit, opens_window_menu};
    use crate::platform::monitor::ScreenRectangle;
    use windows::Win32::UI::WindowsAndMessaging::{
        HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
        SC_CLOSE, SC_KEYMENU,
    };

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
    fn only_alt_space_opens_the_window_menu() {
        let key_menu = SC_KEYMENU as usize;
        assert!(opens_window_menu(key_menu, 0x20));
        assert!(!opens_window_menu(key_menu, 0));
        assert!(!opens_window_menu(key_menu, i32::from(b'f') as isize));
        assert!(!opens_window_menu(SC_CLOSE as usize, 0x20));
    }
}
