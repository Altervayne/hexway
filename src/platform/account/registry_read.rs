//! Reads of the registry values the account needs, a DWORD or a string under
//! the machine's hive or the person's. Never written.

// -- Std Imports --
use std::iter::once;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::PCWSTR;

/// The room for a string value, in characters: a full path fits.
const TEXT_ROOM: usize = 1024;

/// The hive a value is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hive {
    Machine,
    User,
}

impl Hive {
    fn key(self) -> HKEY {
        match self {
            Hive::Machine => HKEY_LOCAL_MACHINE,
            Hive::User => HKEY_CURRENT_USER,
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(once(0)).collect()
}

/// The DWORD `value` under `key`, or `None` when it is absent or not a DWORD.
pub(super) fn dword(hive: Hive, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: NUL-terminated names that outlive the call; a u32 whose size is
    // passed.
    let read = unsafe {
        RegGetValueW(
            hive.key(),
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    (read == ERROR_SUCCESS).then_some(data)
}

/// The string `value` under `key`, or `None` when it is absent, not a string,
/// or longer than the room kept for it.
pub(super) fn text(hive: Hive, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = vec![0u16; TEXT_ROOM];
    let mut size = (TEXT_ROOM * 2) as u32;
    // SAFETY: NUL-terminated names that outlive the call; the buffer holds
    // `size` bytes, which the call writes at most.
    let read = unsafe {
        RegGetValueW(
            hive.key(),
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(TEXT_ROOM);
    Some(String::from_utf16_lossy(&buffer[..length]))
}
