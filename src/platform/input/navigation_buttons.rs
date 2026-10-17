//! Back and Forward in the settings window: a mouse's side buttons
//! (`WM_XBUTTONUP`, answered TRUE so the default processing makes no
//! `WM_APPCOMMAND` of its own) and the keyboard's Browser Back and Forward
//! keys, which arrive as `WM_APPCOMMAND`, as do the side buttons pressed over
//! the caption. Each is handed up as the `GoBack` or `GoForward` command key.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemServices::{APPCOMMAND_BROWSER_BACKWARD, APPCOMMAND_BROWSER_FORWARD};
use windows::Win32::UI::WindowsAndMessaging::{
    FAPPCOMMAND_MASK, WM_APPCOMMAND, WM_XBUTTONUP, XBUTTON1, XBUTTON2,
};

// -- Crate Imports --
use super::{Key, KeyEvent, KeyModifiers};
use super::super::message_loop::with_current_handler;
use super::super::window::WindowHandle;

/// Answer a side button or a Browser key, or `None` to leave the message to
/// the other arms.
pub(in crate::platform) fn handle_navigation_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let key = match message {
        WM_XBUTTONUP => side_button_key((wparam.0 >> 16) as u16)?,
        WM_APPCOMMAND => browser_key(((lparam.0 >> 16) as u32 & 0xFFFF) & !FAPPCOMMAND_MASK)?,
        _ => return None,
    };
    with_current_handler(|handler| {
        let event = KeyEvent::Pressed {
            key,
            modifiers: KeyModifiers::default(),
            repeat: false,
        };
        handler.on_key_input(WindowHandle::from_raw(window), event);
    });
    Some(LRESULT(1))
}

/// The command a side button stands for, from the high word of `wParam`.
fn side_button_key(button: u16) -> Option<Key> {
    match button {
        XBUTTON1 => Some(Key::GoBack),
        XBUTTON2 => Some(Key::GoForward),
        _ => None,
    }
}

/// The command an application command stands for, its device bits taken off.
fn browser_key(command: u32) -> Option<Key> {
    match command {
        command if command == APPCOMMAND_BROWSER_BACKWARD.0 => Some(Key::GoBack),
        command if command == APPCOMMAND_BROWSER_FORWARD.0 => Some(Key::GoForward),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{browser_key, side_button_key};
    use crate::platform::input::Key;

    #[test]
    fn the_side_buttons_and_the_browser_keys_are_back_and_forward() {
        assert_eq!(side_button_key(1), Some(Key::GoBack));
        assert_eq!(side_button_key(2), Some(Key::GoForward));
        assert_eq!(side_button_key(0), None);
        assert_eq!(browser_key(1), Some(Key::GoBack));
        assert_eq!(browser_key(2), Some(Key::GoForward));
        assert_eq!(browser_key(8), None, "volume mute stays Windows'");
    }
}
