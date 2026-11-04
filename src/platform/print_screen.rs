//! The Print Screen key: who it goes to, and Hexway's registration of it.
//! Windows' "Use the Print screen key to open screen capture" option is the
//! `PrintScreenKeyForSnippingEnabled` DWORD under `HKCU\Control Panel\Keyboard`,
//! read and never written; while it holds the key, Hexway never asks for it.
//! The value is absent until the person turns the option either way, and the
//! option is then on from Windows 11 and off before it. Print Screen alone is
//! registered on the host under its own id; a press is noted until the next
//! handler call takes it, and the host hears it as a hotkey press.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED;
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_SNAPSHOT};

// -- Crate Imports --
use super::hotkey::HotkeyError;
use super::most_recent_error_code;
use super::registry_read::{Hive, dword};
use super::taskbar::windows_build;
use super::window::WindowHandle;

/// The id Print Screen is registered under on the host.
pub(super) const PRINT_SCREEN_HOTKEY_ID: i32 = 5;
/// Where Windows keeps its option, under the person's hive, and the value's
/// name.
pub(super) const KEYBOARD_KEY: &str = r"Control Panel\Keyboard";
const SNIPPING_VALUE: &str = "PrintScreenKeyForSnippingEnabled";
/// Windows 11's first build: from it on, an absent value reads as on. Early
/// Windows 11 builds shipped the option off, so there an absent value is
/// read as on while Windows reads it as off: the key is left to Windows,
/// never taken from it. Which build turned the default on is not settled.
const FIRST_BUILD_ON_BY_DEFAULT: u32 = 22000;

thread_local! {
    /// Print Screen was pressed and the press is not yet taken.
    static PRESSED: Cell<bool> = const { Cell::new(false) };
}

/// Who Print Screen goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintScreenOwner {
    /// Windows' screen capture: Hexway does not ask for the key.
    Windows,
    /// Windows' option is off: the key is free to register.
    Free,
}

/// Who Print Screen goes to when Windows' option reads `value` (`None`:
/// absent or not a DWORD) on build `build` (`None`: unknown). Any value but 0
/// is on. An unknown build reads as Windows 11, so the key is never taken
/// from Windows on a guess.
pub fn print_screen_owner(value: Option<u32>, build: Option<u32>) -> PrintScreenOwner {
    let on = match value {
        Some(value) => value != 0,
        None => build.is_none_or(|build| build >= FIRST_BUILD_ON_BY_DEFAULT),
    };
    if on { PrintScreenOwner::Windows } else { PrintScreenOwner::Free }
}

/// Who Print Screen goes to now, by Windows' option.
pub fn read_print_screen_owner() -> PrintScreenOwner {
    print_screen_owner(dword(Hive::User, KEYBOARD_KEY, SNIPPING_VALUE), windows_build())
}

/// Note a press of Print Screen until the next handler call takes it.
pub(super) fn note_print_screen_press() {
    PRESSED.with(|pressed| pressed.set(true));
}

/// Whether Print Screen was pressed since the last call. Presses in between
/// read as one.
pub fn take_print_screen_press() -> bool {
    PRESSED.with(|pressed| pressed.replace(false))
}

// ################
// # Registration #
// ################

/// Print Screen alone, registered on the host, and unregistered when this
/// drops.
pub struct PrintScreenHotkey {
    host: WindowHandle,
}

impl PrintScreenHotkey {
    /// Take Print Screen on `host`. Another app holding it refuses it.
    pub fn register(host: WindowHandle) -> Result<PrintScreenHotkey, HotkeyError> {
        // SAFETY: the host is a valid window owned by this thread; the id is
        // ours and released in `drop`.
        let registered = unsafe {
            RegisterHotKey(Some(host.hwnd()), PRINT_SCREEN_HOTKEY_ID, MOD_NOREPEAT, u32::from(VK_SNAPSHOT.0))
        };
        match registered {
            Ok(()) => Ok(PrintScreenHotkey { host }),
            Err(_) => {
                let code = most_recent_error_code();
                if code == ERROR_HOTKEY_ALREADY_REGISTERED.0 {
                    Err(HotkeyError::TakenByAnotherApp)
                } else {
                    Err(HotkeyError::RegistrationFailed(code))
                }
            }
        }
    }
}

impl Drop for PrintScreenHotkey {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `register` on the same window.
        unsafe {
            let _ = UnregisterHotKey(Some(self.host.hwnd()), PRINT_SCREEN_HOTKEY_ID);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PrintScreenOwner, note_print_screen_press, print_screen_owner, take_print_screen_press};

    #[test]
    fn a_value_set_either_way_decides_whatever_the_build() {
        for build in [None, Some(19045), Some(22000), Some(26200)] {
            assert_eq!(print_screen_owner(Some(1), build), PrintScreenOwner::Windows, "{build:?}");
            assert_eq!(print_screen_owner(Some(2), build), PrintScreenOwner::Windows, "any value but 0 is on");
            assert_eq!(print_screen_owner(Some(0), build), PrintScreenOwner::Free, "{build:?}");
        }
    }

    #[test]
    fn an_absent_value_is_on_from_windows_11_and_off_on_windows_10() {
        assert_eq!(print_screen_owner(None, Some(26200)), PrintScreenOwner::Windows);
        assert_eq!(print_screen_owner(None, Some(22631)), PrintScreenOwner::Windows);
        assert_eq!(print_screen_owner(None, Some(22000)), PrintScreenOwner::Windows, "Windows 11's first build");
        assert_eq!(print_screen_owner(None, Some(21999)), PrintScreenOwner::Free);
        assert_eq!(print_screen_owner(None, Some(19045)), PrintScreenOwner::Free, "Windows 10 22H2");
        assert_eq!(print_screen_owner(None, None), PrintScreenOwner::Windows, "an unknown build leaves it to Windows");
    }

    #[test]
    fn a_press_is_taken_once() {
        take_print_screen_press();
        assert!(!take_print_screen_press());
        note_print_screen_press();
        note_print_screen_press();
        assert!(take_print_screen_press(), "two presses read as one");
        assert!(!take_print_screen_press());
    }
}
