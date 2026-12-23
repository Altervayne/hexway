//! Hotkeys, registered with `RegisterHotKey` on the host, which lives for the
//! whole run: Start's, numbered ones for hives and putting windows back, and
//! plain Esc, held only while a bar is being moved.
//! `WM_HOTKEY` on the host is noted as a pending event, so a press that lands
//! inside a nested pump is delayed, never lost; a numbered press also queues
//! its number. A registration is released when its guard drops, before the
//! host goes.

// -- Std Imports --
use std::cell::RefCell;
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
    UnregisterHotKey, VK_ESCAPE, VK_F1, VK_F24, VK_SPACE,
};

// -- Crate Imports --
use super::most_recent_error_code;
use super::window::WindowHandle;
use crate::config::{HotkeyChord, HotkeyKey};

/// The id the Start hotkey is registered under on the host.
pub(super) const START_HOTKEY_ID: i32 = 1;
/// The id a chord is probed under, never a numbered one.
const PROBE_HOTKEY_ID: i32 = 2;
/// The id plain Esc is registered under while a bar is being moved.
pub(super) const ESCAPE_HOTKEY_ID: i32 = 3;
/// Where numbered hotkeys begin: number `n` is registered as this plus `n`.
const NUMBERED_HOTKEY_BASE: i32 = 0x100;
/// The most numbered hotkeys a run registers.
pub const MOST_NUMBERED_HOTKEYS: u16 = 0x0EFF;

thread_local! {
    /// The numbered hotkeys pressed and not yet taken, oldest first.
    static PRESSED: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// The number a `WM_HOTKEY` id stands for, if it is a numbered hotkey's.
pub(super) fn numbered_hotkey(id: usize) -> Option<u16> {
    let number = id.checked_sub(NUMBERED_HOTKEY_BASE as usize)?;
    u16::try_from(number)
        .ok()
        .filter(|number| *number <= MOST_NUMBERED_HOTKEYS)
}

/// Note a numbered hotkey's press until the next handler call takes it.
pub(super) fn note_numbered_hotkey(number: u16) {
    PRESSED.with(|pressed| pressed.borrow_mut().push(number));
}

/// Every numbered hotkey pressed since the last call, oldest first.
pub fn take_pressed_hotkeys() -> Vec<u16> {
    PRESSED.with(|pressed| std::mem::take(&mut *pressed.borrow_mut()))
}

// ################
// # Registration #
// ################

/// A registered hotkey, unregistered on drop.
pub struct HotkeyRegistration {
    host: WindowHandle,
    chord: HotkeyChord,
    id: i32,
}

impl HotkeyRegistration {
    /// Register `chord` on `host` as Start's hotkey.
    pub fn register(
        host: WindowHandle,
        chord: HotkeyChord,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        register_id(host, START_HOTKEY_ID, chord)
    }

    /// Register `chord` on `host` as the numbered hotkey `number`.
    pub fn register_numbered(
        host: WindowHandle,
        number: u16,
        chord: HotkeyChord,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        let number = number.min(MOST_NUMBERED_HOTKEYS);
        register_id(host, NUMBERED_HOTKEY_BASE + i32::from(number), chord)
    }

    /// The chord this registration holds.
    pub fn chord(&self) -> HotkeyChord {
        self.chord
    }
}

/// The masking chord the Windows key hook injects around a taken Windows key
/// release: Ctrl+Alt+F24. The injection both keeps Explorer from seeing
/// a solo release and fires this hotkey, whose press grants Hexway the
/// foreground (WK-3). Registered while the hook runs; consumed silently by
/// the window procedure.
pub struct WinKeyMaskChord {
    host: WindowHandle,
}

impl WinKeyMaskChord {
    /// Register the masking chord on `host`.
    pub fn register(host: WindowHandle) -> Result<WinKeyMaskChord, HotkeyError> {
        // SAFETY: the host is a valid window owned by this thread; the id is
        // ours and released in `drop`.
        let registered = unsafe {
            RegisterHotKey(
                Some(host.hwnd()),
                super::win_key::WIN_KEY_MASK_HOTKEY_ID,
                HOT_KEY_MODIFIERS((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT).0),
                u32::from(VK_F24.0),
            )
        };
        match registered {
            Ok(()) => Ok(WinKeyMaskChord { host }),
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

impl Drop for WinKeyMaskChord {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `register` on the same window.
        unsafe {
            let _ = UnregisterHotKey(
                Some(self.host.hwnd()),
                super::win_key::WIN_KEY_MASK_HOTKEY_ID,
            );
        }
    }
}

/// Plain Esc, registered on the host while a bar is being moved, and
/// unregistered when this drops, whichever way the move ends.
pub struct EscapeHotkey {
    host: WindowHandle,
}

impl EscapeHotkey {
    /// Take plain Esc on `host`. Another app holding it refuses it.
    pub fn register(host: WindowHandle) -> Result<EscapeHotkey, HotkeyError> {
        // SAFETY: the host is a valid window owned by this thread; the id is
        // ours and released in `drop`.
        let registered = unsafe {
            RegisterHotKey(
                Some(host.hwnd()),
                ESCAPE_HOTKEY_ID,
                MOD_NOREPEAT,
                u32::from(VK_ESCAPE.0),
            )
        };
        match registered {
            Ok(()) => Ok(EscapeHotkey { host }),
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

impl Drop for EscapeHotkey {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `register` on the same window.
        unsafe {
            let _ = UnregisterHotKey(Some(self.host.hwnd()), ESCAPE_HOTKEY_ID);
        }
    }
}

/// Whether `chord` is free: registered under a probe id and released at
/// once. Another app's registration refuses it.
pub fn probe_hotkey(host: WindowHandle, chord: HotkeyChord) -> Result<(), HotkeyError> {
    register_id(host, PROBE_HOTKEY_ID, chord).map(drop)
}

/// Register `chord` under `id`. Holding the chord down does not repeat.
fn register_id(
    host: WindowHandle,
    id: i32,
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
            id,
            HOT_KEY_MODIFIERS(modifiers.0),
            virtual_key(chord.key),
        )
    };
    match registered {
        Ok(()) => Ok(HotkeyRegistration { host, chord, id }),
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

impl Drop for HotkeyRegistration {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `register_id` on the same
        // window.
        unsafe {
            let _ = UnregisterHotKey(Some(self.host.hwnd()), self.id);
        }
    }
}

/// The virtual key a chord's key presses.
pub(super) fn virtual_key(key: HotkeyKey) -> u32 {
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
    use super::{
        ESCAPE_HOTKEY_ID, MOST_NUMBERED_HOTKEYS, NUMBERED_HOTKEY_BASE, PROBE_HOTKEY_ID, START_HOTKEY_ID,
        numbered_hotkey, virtual_key,
    };
    use crate::config::HotkeyKey;
    use crate::platform::print_screen::PRINT_SCREEN_HOTKEY_ID;
    use crate::platform::win_key::WIN_KEY_MASK_HOTKEY_ID;

    #[test]
    fn the_fixed_ids_are_distinct_and_below_the_numbered_ones() {
        let fixed = [START_HOTKEY_ID, PROBE_HOTKEY_ID, ESCAPE_HOTKEY_ID, WIN_KEY_MASK_HOTKEY_ID, PRINT_SCREEN_HOTKEY_ID];
        for (index, id) in fixed.iter().enumerate() {
            assert!(!fixed[index + 1..].contains(id), "the id {id} is used twice");
            assert!(*id > 0 && *id < NUMBERED_HOTKEY_BASE, "the id {id} is outside the fixed range");
            assert_eq!(numbered_hotkey(*id as usize), None, "the id {id} reads as a numbered hotkey");
        }
        assert_eq!(NUMBERED_HOTKEY_BASE, 0x100);
    }

    #[test]
    fn each_key_maps_to_its_virtual_key() {
        assert_eq!(virtual_key(HotkeyKey::Space), 0x20);
        assert_eq!(virtual_key(HotkeyKey::Letter(b'K')), 0x4B);
        assert_eq!(virtual_key(HotkeyKey::Digit(b'3')), 0x33);
        assert_eq!(virtual_key(HotkeyKey::Function(1)), 0x70);
        assert_eq!(virtual_key(HotkeyKey::Function(24)), 0x87);
    }

    #[test]
    fn only_numbered_ids_name_a_number_and_start_is_never_one() {
        assert_eq!(numbered_hotkey(1), None);
        assert_eq!(numbered_hotkey(0x100), Some(0));
        assert_eq!(numbered_hotkey(0x105), Some(5));
        assert_eq!(
            numbered_hotkey(0x100 + usize::from(MOST_NUMBERED_HOTKEYS)),
            Some(MOST_NUMBERED_HOTKEYS)
        );
        assert_eq!(
            numbered_hotkey(0x100 + usize::from(MOST_NUMBERED_HOTKEYS) + 1),
            None
        );
    }
}
