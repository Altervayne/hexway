//! A window's visible frame: what DWM draws of it, without the invisible
//! resize borders that `GetWindowRect` includes. Placement aims at the visible
//! frame, so two windows split side by side meet with no gap, and a preview
//! crops its thumbnail to it. Both reads ask DWM and the window manager, never
//! the window's own thread, so a hung window cannot hold the caller.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use crate::platform::monitor::ScreenRectangle;

/// The window's rectangle as the window manager keeps it, borders included.
pub(in crate::platform) fn outer_rect(window: HWND) -> Option<ScreenRectangle> {
    let mut rect = RECT::default();
    // SAFETY: writes the window's rectangle into the local.
    unsafe { GetWindowRect(window, &mut rect) }
        .ok()
        .map(|()| rectangle(rect))
}

/// The window's visible frame, or its rectangle when DWM cannot say.
pub(in crate::platform) fn visible_rect(window: HWND) -> Option<ScreenRectangle> {
    let mut rect = RECT::default();
    // SAFETY: reads a RECT-sized attribute into a RECT.
    let read = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut core::ffi::c_void,
            size_of::<RECT>() as u32,
        )
    };
    match read {
        Ok(()) => Some(rectangle(rect)),
        Err(_) => outer_rect(window),
    }
}

impl ForeignWindow {
    /// The visible frame, in physical screen pixels, while the window lives.
    pub fn visible_frame(self) -> Option<ScreenRectangle> {
        if !self.is_alive() {
            return None;
        }
        visible_rect(self.handle())
    }

    /// The visible frame relative to the window's own rectangle: what a
    /// preview shows of it, so its invisible borders never show as a gap.
    pub fn visible_part(self) -> Option<ScreenRectangle> {
        let handle = self.handle();
        let (outer, visible) = (outer_rect(handle)?, visible_rect(handle)?);
        Some(ScreenRectangle {
            left: visible.left - outer.left,
            top: visible.top - outer.top,
            right: visible.right - outer.left,
            bottom: visible.bottom - outer.top,
        })
    }
}

fn rectangle(rect: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}
