//! The window Setup and the uninstaller show: the settings window's frame,
//! Hexway's own caption drawn in the client area, at a fixed size, with only
//! Minimize and Close. A property marks it while it lives, so a second Setup
//! or uninstaller, which finds the setup lock taken, brings this one forward
//! instead of opening another. Its title is its own, never the host's, so a
//! Hexway starting meanwhile never hands over to it.

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetPropW, IsIconic, RemovePropW, SW_RESTORE, SetForegroundWindow, SetPropW, ShowWindow,
    WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
    WS_THICKFRAME,
};
use windows::core::{HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::Error;
use super::monitor::ScreenRectangle;
use super::window::{Window, WindowHandle};
use super::window_class::{HEXWAY_WINDOW_CLASS_NAME, create_hexway_window};
use super::window_frame::frame_thickness_at;
use super::window_roles::WindowRole;

/// The property an installer window carries while it lives.
const INSTALLER_MARK: PCWSTR = w!("Hexway.Installer");

/// The installer's window, its mark taken off before it is destroyed.
pub struct InstallerWindow {
    window: Window,
}

impl InstallerWindow {
    pub fn handle(&self) -> WindowHandle {
        self.window.handle()
    }

    pub fn window(&self) -> &Window {
        &self.window
    }
}

impl Drop for InstallerWindow {
    fn drop(&mut self) {
        // SAFETY: a property on this thread's own window, still alive.
        unsafe {
            let _ = RemovePropW(self.window.handle().hwnd(), INSTALLER_MARK);
        }
    }
}

/// Create the installer's window, hidden, its client area at `client`
/// (physical pixels) on a screen of `dpi`, `client_dips` in DIPs: its caption
/// is Hexway's own, so only the left, right and bottom frame lie outside.
/// `title` names it in Alt+Tab and on the taskbar.
pub fn create_installer_window(
    client: ScreenRectangle,
    dpi: u32,
    client_dips: (u32, u32),
    title: &str,
) -> Result<InstallerWindow, Error> {
    let title = HSTRING::from(title);
    let frame = frame_thickness_at(dpi);
    let placement = ScreenRectangle {
        left: client.left - frame,
        top: client.top,
        right: client.right + frame,
        bottom: client.bottom + frame,
    };
    // The resizing frame is the one the settings window's frame handling is
    // built on; the fixed size keeps it from resizing anything.
    let window = create_hexway_window(
        WindowRole::Settings,
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX,
        WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
        PCWSTR(title.as_ptr()),
        placement,
    )?;
    let handle = window.handle();
    handle.set_fixed_size(client_dips.0, client_dips.1);
    handle.refresh_frame();
    // SAFETY: a property on this thread's own window, removed on drop.
    unsafe {
        let _ = SetPropW(handle.hwnd(), INSTALLER_MARK, Some(HANDLE(1 as _)));
    }
    Ok(InstallerWindow { window })
}

/// Bring the installer window another Setup or uninstaller shows forward,
/// restored when minimized. Returns whether there was one.
pub fn bring_installer_forward() -> bool {
    let mut after: Option<HWND> = None;
    // SAFETY: a search of top-level windows by class; reads a property of
    // each and only shows and raises the one marked.
    unsafe {
        while let Ok(window) = FindWindowExW(None, after, HEXWAY_WINDOW_CLASS_NAME, PCWSTR::null()) {
            after = Some(window);
            if GetPropW(window, INSTALLER_MARK).is_invalid() {
                continue;
            }
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
            return true;
        }
    }
    false
}
