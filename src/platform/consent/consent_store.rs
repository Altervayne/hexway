//! Reading one capability's entries: every app key under it, and every
//! program key under its `NonPackaged` key, each with its two times. The
//! keys are opened for reading only and closed on every path. A key that
//! cannot be opened, or holds no entry with both times, reads as `None`:
//! the application shows nothing it cannot read. The entries read are
//! capped, so a flooded key costs a bounded scan. A capability's privacy
//! switches are read here too.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{PCWSTR, PWSTR, w};

// -- Crate Imports --
use super::super::registry_read::{Hive, text};
use super::{ConsentCapability, ConsentEntry, capability_key, capability_path};

/// The most entries read from one capability.
const MOST_ENTRIES: usize = 4096;
/// A key name's room: registry key names stop at 255 characters.
const NAME_ROOM: usize = 256;
/// The value a privacy switch is written in, and its word for off.
const SWITCH: &str = "Value";
const DENY: &str = "Deny";

/// A registry key opened for reading, closed on drop.
pub(in crate::platform) struct OpenKey(pub(in crate::platform) HKEY);

impl OpenKey {
    /// Open `path` (NUL-terminated) under `parent` for reading.
    pub(in crate::platform) fn open(parent: HKEY, path: &[u16]) -> Option<OpenKey> {
        let mut key = HKEY::default();
        // SAFETY: a NUL-terminated path that outlives the call; `key` is
        // written only on success.
        let opened = unsafe { RegOpenKeyExW(parent, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
        (opened == ERROR_SUCCESS).then_some(OpenKey(key))
    }
}

impl Drop for OpenKey {
    fn drop(&mut self) {
        // SAFETY: closes the key this value opened, once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// The name of `key`'s subkey at `index`, NUL-terminated, until there are
/// no more.
pub(in crate::platform) fn subkey_name(key: &OpenKey, index: u32) -> Option<Vec<u16>> {
    let mut name = [0u16; NAME_ROOM];
    let mut length = NAME_ROOM as u32;
    // SAFETY: `name` holds `length` characters; the call writes at most that
    // many and sets `length` to what it wrote, without the NUL.
    let found = unsafe { RegEnumKeyExW(key.0, index, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None) };
    if found == ERROR_NO_MORE_ITEMS || found != ERROR_SUCCESS {
        return None;
    }
    let mut named: Vec<u16> = name[..(length as usize).min(NAME_ROOM - 1)].to_vec();
    named.push(0);
    Some(named)
}

/// The QWORD `value` of `key`'s subkey `subkey`, zero when it is absent.
fn time_of(key: &OpenKey, subkey: &[u16], value: PCWSTR) -> Option<u64> {
    let mut time: u64 = 0;
    let mut size = std::mem::size_of::<u64>() as u32;
    // SAFETY: `subkey` is NUL-terminated and `value` static; the buffer is a
    // u64 whose size is passed.
    let read = unsafe {
        RegGetValueW(
            key.0,
            PCWSTR(subkey.as_ptr()),
            value,
            RRF_RT_REG_QWORD,
            None,
            Some((&mut time as *mut u64).cast()),
            Some(&mut size),
        )
    };
    (read == ERROR_SUCCESS).then_some(time)
}

/// Every entry directly under `key`, into `entries`; the `NonPackaged` key
/// when `nested` is given, its own entries read in turn.
fn read_entries(key: &OpenKey, entries: &mut Vec<ConsentEntry>, nested: bool) {
    for index in 0.. {
        if entries.len() >= MOST_ENTRIES {
            return;
        }
        let Some(name) = subkey_name(key, index) else {
            return;
        };
        let text = String::from_utf16_lossy(&name[..name.len() - 1]);
        if nested && text.eq_ignore_ascii_case("NonPackaged") {
            if let Some(programs) = OpenKey::open(key.0, &name) {
                read_entries(&programs, entries, false);
            }
            continue;
        }
        let start = time_of(key, &name, w!("LastUsedTimeStart"));
        let stop = time_of(key, &name, w!("LastUsedTimeStop"));
        if let (Some(last_start), Some(last_stop)) = (start, stop) {
            entries.push(ConsentEntry { name: text, last_start, last_stop });
        }
    }
}

/// Every app entry of `capability` now, or `None` when its key cannot be
/// read or holds no entry with both times.
pub fn read_consent(capability: ConsentCapability) -> Option<Vec<ConsentEntry>> {
    let key = OpenKey::open(HKEY_CURRENT_USER, &capability_path(capability))?;
    let mut entries = Vec::new();
    read_entries(&key, &mut entries, true);
    (!entries.is_empty()).then_some(entries)
}

/// Whether Windows keeps this program from `capability`: its switch for the
/// device, for every app or for desktop apps is off. A switch that cannot
/// be read allows it.
pub fn consent_denied(capability: ConsentCapability) -> bool {
    let key = capability_key(capability);
    let desktop_apps = format!("{key}\\NonPackaged");
    denies(&[text(Hive::Machine, &key, SWITCH), text(Hive::User, &key, SWITCH), text(Hive::User, &desktop_apps, SWITCH)])
}

/// Whether any of the switches read says off.
fn denies(switches: &[Option<String>]) -> bool {
    switches.iter().flatten().any(|switch| switch.eq_ignore_ascii_case(DENY))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpenKey, denies};
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    #[test]
    fn a_key_that_is_not_there_opens_as_none() {
        let path: Vec<u16> = "Software\\Hexway\\No\\Such\\Key\\8f3a\0".encode_utf16().collect();
        assert!(OpenKey::open(HKEY_CURRENT_USER, &path).is_none());
    }

    #[test]
    fn any_switch_that_says_deny_keeps_the_capability_and_one_unread_allows_it() {
        let said = |word: &str| Some(word.to_owned());
        assert!(!denies(&[said("Allow"), None, said("Allow")]));
        assert!(!denies(&[None, None, None]), "nothing written: allowed");
        assert!(denies(&[said("Allow"), said("Allow"), said("Deny")]), "desktop apps kept out");
        assert!(denies(&[said("deny"), None, None]), "the device's switch off");
    }
}
