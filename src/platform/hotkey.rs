//! The Start hotkey, registered with `RegisterHotKey` on the host, which lives
//! for the whole run. `WM_HOTKEY` on the host is noted as a pending event, so a
//! press that lands inside a nested pump is delayed, never lost. The
//! registration is released when its guard drops, before the host goes.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
    UnregisterHotKey, VK_F1, VK_SPACE,
};

// -- Crate Imports --
use super::most_recent_error_code;
use super::window::WindowHandle;
use crate::config::{HotkeyChord, HotkeyKey};

/// The id the Start hotkey is registered under on the host.
pub(super) const START_HOTKEY_ID: i32 = 1;

// ################
// # Registration #
// ################

/// A registered Start hotkey, unregistered on drop.
pub struct HotkeyRegistration {
    host: WindowHandle,
    chord: HotkeyChord,
}

impl HotkeyRegistration {
    /// Register `chord` on `host`. Holding the chord down does not repeat.
    pub fn register(
        host: WindowHandle,
        chord: HotkeyChord,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        let mut modifiers = MOD_NOREPEAT;
        for (held, modifier) in [
            (chord.control, MOD_CONTROL),
            (chord.alt, MOD_ALT),
            (chord.shift, MOD_SHIFT),
        ] {
            if held {
                modifiers |= modifier;
            }
        }
        // SAFETY: the host is a valid window owned by this thread; the id is
        // ours and released in `drop`.
        let registered = unsafe {
            RegisterHotKey(
                Some(host.hwnd()),
                START_HOTKEY_ID,
                HOT_KEY_MODIFIERS(modifiers.0),
                virtual_key(chord.key),
            )
        };
        match registered {
            Ok(()) => Ok(HotkeyRegistration { host, chord }),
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

    /// The chord this registration holds.
    pub fn chord(&self) -> HotkeyChord {
        self.chord
    }
}

impl Drop for HotkeyRegistration {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `register` on the same window.
        unsafe {
            let _ = UnregisterHotKey(Some(self.host.hwnd()), START_HOTKEY_ID);
        }
    }
}

/// The virtual key a chord's key presses.
fn virtual_key(key: HotkeyKey) -> u32 {
    match key {
        // Letters and digits are their own upper-case ASCII codes.
        HotkeyKey::Letter(code) | HotkeyKey::Digit(code) => u32::from(code),
        HotkeyKey::Function(number) => u32::from(VK_F1.0) + u32::from(number) - 1,
        HotkeyKey::Space => u32::from(VK_SPACE.0),
    }
}

// #########
// # Error #
// #########

/// Why a hotkey could not be registered.
#[derive(Debug, PartialEq, Eq)]
pub enum HotkeyError {
    /// Another application holds the chord.
    TakenByAnotherApp,
    RegistrationFailed(u32),
}

impl Display for HotkeyError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            HotkeyError::TakenByAnotherApp => write!(formatter, "another app already uses it"),
            HotkeyError::RegistrationFailed(code) => {
                write!(formatter, "registration failed (win32 error 0x{code:08X})")
            }
        }
    }
}

impl StandardError for HotkeyError {}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::virtual_key;
    use crate::config::HotkeyKey;

    #[test]
    fn each_key_maps_to_its_virtual_key() {
        assert_eq!(virtual_key(HotkeyKey::Space), 0x20);
        assert_eq!(virtual_key(HotkeyKey::Letter(b'K')), 0x4B);
        assert_eq!(virtual_key(HotkeyKey::Digit(b'3')), 0x33);
        assert_eq!(virtual_key(HotkeyKey::Function(1)), 0x70);
        assert_eq!(virtual_key(HotkeyKey::Function(24)), 0x87);
    }
}
