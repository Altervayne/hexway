//! What the app asks of a window whose caption Hexway draws itself, the
//! settings window's and the installer's: where its caption and buttons sit
//! for the hit test, how small it may be or that it keeps one size, the
//! frame recomputed once it is created, and the frame DWM paints around it.

// -- Std Imports --
use core::ffi::c_void;

// -- Windows Imports --
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos,
};
use windows::core::BOOL;

// -- Crate Imports --
use super::window::WindowHandle;
use super::window_frame::CaptionHitMap;
use super::window_state::window_state_mut;

impl WindowHandle {
    /// Hand the window procedure where the caption and its buttons now sit.
    pub fn set_caption_hit_map(self, map: CaptionHitMap) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.caption = Some(map);
        }
    }

    /// Keep the window above every other that is not top-most (`on`), or put
    /// it back among them, without moving, sizing or activating it.
    pub fn set_keep_on_top(self, on: bool) {
        let band = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
        // SAFETY: `self.hwnd()` is a window this thread made; the call changes
        // only its place in the z-order.
        unsafe {
            let _ = SetWindowPos(self.hwnd(), Some(band), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// The smallest client the person can size the window to, in DIPs.
    pub fn set_minimum_size(self, width: u32, height: u32) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.minimum_size = Some((width, height));
        }
    }

    /// Keep the client at this size, in DIPs: the borders do not resize it
    /// and nothing maximizes it.
    pub fn set_fixed_size(self, width: u32, height: u32) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.minimum_size = Some((width, height));
            state.fixed_size = true;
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
