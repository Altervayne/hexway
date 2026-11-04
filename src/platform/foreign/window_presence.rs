//! How another process's window shows right now: visible, cloaked,
//! minimized, its frame's size and whether it lies on a screen, and whether it
//! is layered fully transparent. A window Win32 calls visible can still show
//! nothing: drawn off every screen, sized to nothing, or with an alpha of
//! zero. Local reads only; nothing is sent to the window, so a hung app never
//! holds the caller.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetLastActivePopup, GetLayeredWindowAttributes, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible,
    LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, WS_EX_LAYERED,
};

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, is_cloaked, process_of};

/// How a window shows at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowPresence {
    pub visible: bool,
    pub cloaked: bool,
    pub minimized: bool,
    /// Some part of its frame lies on a screen.
    pub on_screen: bool,
    pub width: i32,
    pub height: i32,
    /// Layered with a constant alpha of zero: drawn fully transparent.
    pub layered_transparent: bool,
}

/// How `window` shows now, or `None` when the handle no longer names it.
pub fn window_presence(window: ForeignWindow) -> Option<WindowPresence> {
    window.is_alive().then(|| presence_of(window.handle()))
}

/// How the window a switch to `window` brings forward shows now: its last
/// active popup or owned window, else itself, as `bring_forward` picks it.
/// `None` when the handle no longer names `window`.
pub fn switch_target_presence(window: ForeignWindow) -> Option<WindowPresence> {
    if !window.is_alive() {
        return None;
    }
    let handle = window.handle();
    // SAFETY: reads which of the window's owned windows was active last.
    let popup = unsafe { GetLastActivePopup(handle) };
    Some(presence_of(if popup.0.is_null() { handle } else { popup }))
}

/// How the window with handle bits `bits` shows now, or `None` when they
/// name no window.
pub fn window_presence_bits(bits: isize) -> Option<WindowPresence> {
    let window = HWND(bits as *mut core::ffi::c_void);
    process_of(window).map(|_| presence_of(window))
}

fn presence_of(window: HWND) -> WindowPresence {
    let mut frame = RECT::default();
    // SAFETY: writes the window's frame into the local; any handle.
    let measured = unsafe { GetWindowRect(window, &mut frame) }.is_ok();
    // SAFETY: any rectangle; with no default, a frame on no screen yields none.
    let on_screen = measured && !unsafe { MonitorFromRect(&frame, MONITOR_DEFAULTTONULL) }.is_invalid();
    // SAFETY: each is a read of the window's own state on any handle.
    let (visible, minimized) = unsafe { (IsWindowVisible(window).as_bool(), IsIconic(window).as_bool()) };
    WindowPresence {
        visible,
        cloaked: is_cloaked(window),
        minimized,
        on_screen,
        width: if measured { frame.right - frame.left } else { 0 },
        height: if measured { frame.bottom - frame.top } else { 0 },
        layered_transparent: layered_transparent(window),
    }
}

/// Whether `window` is layered with a constant alpha of zero. A layered
/// window drawn through `UpdateLayeredWindow` has no attributes to read, and
/// reads as not transparent.
fn layered_transparent(window: HWND) -> bool {
    // SAFETY: reads the window's extended style on any handle.
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    if style & WS_EX_LAYERED.0 == 0 {
        return false;
    }
    let mut alpha = 0u8;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
    // SAFETY: writes the alpha and flags into the locals; nothing is sent.
    let read = unsafe { GetLayeredWindowAttributes(window, None, Some(&mut alpha), Some(&mut flags)) };
    read.is_ok() && flags.0 & LWA_ALPHA.0 != 0 && alpha == 0
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ForeignWindow, switch_target_presence, window_presence, window_presence_bits};
    use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

    #[test]
    fn the_desktop_window_shows_on_a_screen_and_a_handle_naming_nothing_reads_none() {
        // SAFETY: returns the desktop window's handle and takes nothing.
        let desktop = unsafe { GetDesktopWindow() };
        let token = ForeignWindow::from_handle(desktop).expect("the desktop window has a process");
        let presence = window_presence(token).expect("the desktop window is there");
        assert!(presence.visible && presence.on_screen && !presence.minimized);
        assert!(presence.width > 0 && presence.height > 0);
        assert!(!presence.layered_transparent);
        assert_eq!(window_presence_bits(token.bits()), Some(presence));
        assert_eq!(switch_target_presence(token), Some(presence), "nothing owned: the window itself");
        assert_eq!(switch_target_presence(ForeignWindow::for_test(token.bits(), token.process_id() + 4)), None);
        assert_eq!(window_presence_bits(0), None);
    }
}
