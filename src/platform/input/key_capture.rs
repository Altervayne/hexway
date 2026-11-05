//! Recording a shortcut. While a window is in capture mode every key reaches
//! it raw, going down and coming up, with the modifiers held and whether a
//! Win key is down; nothing types, opens the window menu or closes the window,
//! so Alt+F4 and Alt+Space are recorded rather than acted on. With an input
//! method on, a key arrives as the process key; its real key is read back from
//! the scan code. Chords another app or Hexway itself registered never arrive
//! here at all: `RegisterHotKey` takes them first.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_ESCAPE,
    VK_ADD, VK_DOWN, VK_F1, VK_F24, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_OEM_MINUS, VK_OEM_PLUS, VK_PROCESSKEY, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT,
    VK_RWIN, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_SUBTRACT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SC_KEYMENU, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSCHAR, WM_SYSCOMMAND, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

// -- Crate Imports --
use super::{CapturedKey, KeyEvent, KeyModifiers, RawKey};
use super::super::message_loop::with_current_handler;
use super::super::window::WindowHandle;
use super::super::window_state::window_state_mut;

impl WindowHandle {
    /// Start or end recording a shortcut in this window.
    pub fn set_key_capture(self, capturing: bool) {
        if let Some(state) = window_state_mut(self.hwnd()) {
            state.key_capture = capturing;
        }
    }
}

/// Answer a key message for a window in capture mode, or `None` when the
/// window is not recording.
pub(in crate::platform) fn handle_captured_key(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if !window_state_mut(window).is_some_and(|state| state.key_capture) {
        return None;
    }
    let released = match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => false,
        WM_KEYUP | WM_SYSKEYUP => true,
        WM_CHAR | WM_SYSCHAR => return Some(LRESULT(0)),
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_KEYMENU => return Some(LRESULT(0)),
        _ => return None,
    };
    let mut virtual_key = wparam.0 as u16;
    if virtual_key == VK_PROCESSKEY.0 {
        let scan_code = ((lparam.0 >> 16) & 0xFF) as u32;
        // SAFETY: a pure translation of a scan code; no state is touched.
        virtual_key = unsafe { MapVirtualKeyW(scan_code, MAPVK_VSC_TO_VK_EX) } as u16;
    }
    let held = |key: VIRTUAL_KEY| {
        // SAFETY: reads this thread's key state as of the message.
        let state = unsafe { GetKeyState(i32::from(key.0)) };
        state < 0
    };
    let event = KeyEvent::Captured(CapturedKey {
        key: raw_key(virtual_key),
        modifiers: KeyModifiers {
            shift: held(VK_SHIFT),
            control: held(VK_CONTROL),
            alt: held(VK_MENU),
        },
        windows: held(VK_LWIN) || held(VK_RWIN),
        released,
    });
    with_current_handler(|handler| handler.on_key_input(WindowHandle::from_raw(window), event));
    Some(LRESULT(0))
}

/// What a virtual key is, as a recorded shortcut reads it.
pub(in crate::platform) fn raw_key(virtual_key: u16) -> RawKey {
    let key = VIRTUAL_KEY(virtual_key);
    let modifiers = [
        VK_SHIFT,
        VK_CONTROL,
        VK_MENU,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_LMENU,
        VK_RMENU,
        VK_LWIN,
        VK_RWIN,
    ];
    if modifiers.contains(&key) {
        return RawKey::Modifier;
    }
    match virtual_key {
        // Letters and digits are their own upper-case ASCII codes.
        0x41..=0x5A => RawKey::Letter(virtual_key as u8),
        0x30..=0x39 => RawKey::Digit(virtual_key as u8),
        code if (VK_F1.0..=VK_F24.0).contains(&code) => {
            RawKey::Function((code - VK_F1.0 + 1) as u8)
        }
        code if code == VK_SPACE.0 => RawKey::Space,
        code if code == VK_ESCAPE.0 => RawKey::Escape,
        code if code == VK_TAB.0 => RawKey::Tab,
        code if code == VK_RETURN.0 => RawKey::Command,
        code if code == VK_BACK.0 => RawKey::Backspace,
        code if code == VK_UP.0 => RawKey::Up,
        code if code == VK_DOWN.0 => RawKey::Down,
        code if code == VK_LEFT.0 => RawKey::Left,
        code if code == VK_RIGHT.0 => RawKey::Right,
        code if code == VK_OEM_PLUS.0 || code == VK_ADD.0 => RawKey::Plus,
        code if code == VK_OEM_MINUS.0 || code == VK_SUBTRACT.0 => RawKey::Minus,
        code if code == VK_SNAPSHOT.0 => RawKey::PrintScreen,
        _ => RawKey::Other,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::raw_key;
    use crate::platform::input::RawKey;

    #[test]
    fn each_key_reads_as_what_a_shortcut_can_end_on() {
        assert_eq!(raw_key(0x4B), RawKey::Letter(b'K'));
        assert_eq!(raw_key(0x32), RawKey::Digit(b'2'));
        assert_eq!(raw_key(0x70), RawKey::Function(1));
        assert_eq!(raw_key(0x87), RawKey::Function(24));
        assert_eq!(raw_key(0x20), RawKey::Space);
        assert_eq!(raw_key(0x1B), RawKey::Escape);
        assert_eq!(raw_key(0x10), RawKey::Modifier);
        assert_eq!(raw_key(0x5B), RawKey::Modifier);
        assert_eq!(raw_key(0x0D), RawKey::Command);
        assert_eq!(raw_key(0x09), RawKey::Tab);
        assert_eq!(raw_key(0x2D), RawKey::Other);
        assert_eq!(raw_key(0x08), RawKey::Backspace);
        assert_eq!([0x26, 0x28, 0x25, 0x27].map(raw_key), [RawKey::Up, RawKey::Down, RawKey::Left, RawKey::Right]);
        assert_eq!([0xBB, 0x6B].map(raw_key), [RawKey::Plus; 2]);
        assert_eq!([0xBD, 0x6D].map(raw_key), [RawKey::Minus; 2]);
        assert_eq!(raw_key(0x2C), RawKey::PrintScreen);
    }
}
