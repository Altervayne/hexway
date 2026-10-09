//! What the app asks of the settings window, the one Hexway window a person
//! sizes, minimizes and maximizes. A size or show change made from inside a
//! handler would send its `WM_SIZE` while the handler is on the stack, where
//! the guard drops it; so minimize, maximize, restore and close are posted as
//! system commands and arrive later through the default processing, the same
//! path the window menu takes. After the few synchronous calls that remain
//! (creation, the first show), the app reads the client size back itself.

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, IsIconic, IsZoomed, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE,
    SC_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, SetWindowTextW, ShowWindow, WM_SYSCOMMAND,
};
use windows::core::HSTRING;

// -- Crate Imports --
use super::window::{PhysicalSize, WindowHandle};

/// A command the window takes as if from its window menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemCommand {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl WindowHandle {
    /// Post `command` to the window: it runs after the current handler,
    /// through the default processing, so the sizes it causes are delivered.
    pub fn post_system_command(self, command: SystemCommand) {
        let code = match command {
            SystemCommand::Minimize => SC_MINIMIZE,
            SystemCommand::Maximize => SC_MAXIMIZE,
            SystemCommand::Restore => SC_RESTORE,
            SystemCommand::Close => SC_CLOSE,
        };
        // SAFETY: posts to one of this thread's own windows; nothing waits.
        unsafe {
            let _ = PostMessageW(
                Some(self.hwnd()),
                WM_SYSCOMMAND,
                WPARAM(code as usize),
                LPARAM(0),
            );
        }
    }

    /// The client area's size in physical pixels, read now.
    pub fn client_size(self) -> PhysicalSize {
        let mut client = RECT::default();
        // SAFETY: a valid window owned by this thread; the rectangle is ours.
        unsafe {
            let _ = GetClientRect(self.hwnd(), &mut client);
        }
        PhysicalSize {
            width: client.right.max(0) as u32,
            height: client.bottom.max(0) as u32,
        }
    }

    pub fn is_minimized(self) -> bool {
        // SAFETY: a query on a valid window.
        unsafe { IsIconic(self.hwnd()) }.as_bool()
    }

    pub fn is_maximized(self) -> bool {
        // SAFETY: a query on a valid window.
        unsafe { IsZoomed(self.hwnd()) }.as_bool()
    }

    /// Show the window at its normal size. It activates only when Windows
    /// lets Hexway take the foreground; the caller asks for it separately.
    pub fn show_normal(self) {
        // SAFETY: a valid window owned by this thread.
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_SHOWNORMAL);
        }
    }

    /// Give the window a new title, the name Alt+Tab and the taskbar show.
    pub fn set_title(self, title: &str) {
        // SAFETY: a valid window owned by this thread; the text outlives the call.
        unsafe {
            let _ = SetWindowTextW(self.hwnd(), &HSTRING::from(title));
        }
    }

    /// Ask for the foreground, spending the right a click or a launch gave
    /// Hexway. Returns whether Windows granted it.
    pub fn request_foreground(self) -> bool {
        // SAFETY: a valid window owned by this thread.
        unsafe { SetForegroundWindow(self.hwnd()) }.as_bool()
    }
}
