//! Reads of registry values: a DWORD or a string under the machine's hive or
//! the person's, and the names of a key's subkeys. Never written.

// -- Std Imports --
use std::iter::once;

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{PCWSTR, PWSTR};

/// The room for a string value, in characters: a full path fits.
const TEXT_ROOM: usize = 1024;
/// The room for a subkey's name, in characters: the registry's own limit.
const NAME_ROOM: usize = 256;
/// The most subkeys one read lists.
const MOST_SUBKEYS: u32 = 1024;

/// The hive a value is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) enum Hive {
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
pub(in crate::platform) fn dword(hive: Hive, key: &str, value: &str) -> Option<u32> {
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
pub(in crate::platform) fn text(hive: Hive, key: &str, value: &str) -> Option<String> {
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

/// The names of `key`'s subkeys, in the registry's order; none when the key
/// is absent. At most `MOST_SUBKEYS` are listed.
pub(in crate::platform) fn subkeys(hive: Hive, key: &str) -> Vec<String> {
    let key = wide(key);
    let mut opened = HKEY::default();
    // SAFETY: a NUL-terminated name that outlives the call; the handle is
    // written only on success and closed below.
    let open = unsafe { RegOpenKeyExW(hive.key(), PCWSTR(key.as_ptr()), None, KEY_ENUMERATE_SUB_KEYS, &mut opened) };
    if open != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    for index in 0..MOST_SUBKEYS {
        let mut name = vec![0u16; NAME_ROOM];
        let mut length = NAME_ROOM as u32;
        // SAFETY: an open key; the buffer holds `length` characters, which
        // the call writes at most, and it reports how many it wrote.
        let read = unsafe {
            RegEnumKeyExW(opened, index, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None)
        };
        if read != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&name[..(length as usize).min(NAME_ROOM)]));
    }
    // SAFETY: the key opened above, closed once.
    let _ = unsafe { RegCloseKey(opened) };
    names
}
