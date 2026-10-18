//! The Installed apps entry as it was before Setup rewrote it, so a run that
//! fails past its commit point can put it back: every value with its kind and
//! bytes, or that there was no entry. Putting it back takes the entry away and
//! writes the old values again; an entry that held no value comes back as
//! none. The key is a parameter, so tests use a scratch key of their own.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegEnumValueW, RegOpenKeyExW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, PWSTR};

// -- Crate Imports --
use super::apps_entry::remove_apps_entry;
use crate::platform::run_at_sign_in::{RunValueFailed, checked, wide};

/// A value name's room: registry value names stop at 16,383 characters.
const NAME_ROOM: usize = 16_384;
/// The first room for a value's bytes; a larger value asks for more.
const DATA_ROOM: usize = 1024;

/// One value as the registry holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldValue {
    /// NUL-terminated.
    name: Vec<u16>,
    kind: u32,
    data: Vec<u8>,
}

/// The entry as it was: its values, or `None` when there was no entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppsEntrySnapshot(Option<Vec<HeldValue>>);

/// Read the entry at `key_path` as it is now.
pub fn snapshot_apps_entry(key_path: &str) -> Result<AppsEntrySnapshot, RunValueFailed> {
    let path = wide(key_path);
    let mut key = HKEY::default();
    // SAFETY: a NUL-terminated path that outlives the call; `key` is written
    // only on success and closed below.
    let opened = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
    if opened == ERROR_FILE_NOT_FOUND {
        return Ok(AppsEntrySnapshot(None));
    }
    checked(opened)?;
    let values = held_values(key);
    // SAFETY: closes the key opened above, once.
    unsafe {
        let _ = RegCloseKey(key);
    }
    values.map(|values| AppsEntrySnapshot(Some(values)))
}

/// Every value of the open `key`, in order.
fn held_values(key: HKEY) -> Result<Vec<HeldValue>, RunValueFailed> {
    let mut values = Vec::new();
    let mut name = vec![0u16; NAME_ROOM];
    let mut data = vec![0u8; DATA_ROOM];
    let mut index = 0;
    loop {
        let mut name_length = NAME_ROOM as u32;
        let mut data_length = data.len() as u32;
        let mut kind = 0u32;
        // SAFETY: an open key; the name and data buffers hold the lengths
        // handed over, and the lengths are written back.
        let read = unsafe {
            RegEnumValueW(
                key,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_length,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut data_length),
            )
        };
        if read == ERROR_NO_MORE_ITEMS {
            return Ok(values);
        }
        if read == ERROR_MORE_DATA {
            let room = (data_length as usize).max(data.len() * 2);
            data.resize(room, 0);
            continue;
        }
        checked(read)?;
        let mut held_name = name[..name_length as usize].to_vec();
        held_name.push(0);
        values.push(HeldValue { name: held_name, kind, data: data[..data_length as usize].to_vec() });
        index += 1;
    }
}

/// Put the entry at `key_path` back as `snapshot` holds it.
pub fn restore_apps_entry(key_path: &str, snapshot: &AppsEntrySnapshot) -> Result<(), RunValueFailed> {
    remove_apps_entry(key_path)?;
    let Some(values) = &snapshot.0 else {
        return Ok(());
    };
    let key = wide(key_path);
    for value in values {
        // SAFETY: the key, name and data outlive the call, and the size is
        // exactly the bytes held.
        checked(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.name.as_ptr()),
                value.kind,
                Some(value.data.as_ptr().cast()),
                value.data.len() as u32,
            )
        })?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{restore_apps_entry, snapshot_apps_entry};
    use crate::config::AppsEntryValue;
    use crate::platform::install::apps_entry::{remove_apps_entry, write_apps_entry};
    use crate::platform::run_at_sign_in::{RunValue, read_run_value};

    /// A key no one else uses, apart from this file's own tests.
    const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchAppsEntrySnapshot";
    const SCRATCH: &str = r"Software\HexwayTestScratchAppsEntrySnapshot\Hexway";

    fn text(name: &'static str) -> Option<String> {
        read_run_value(RunValue { key_path: SCRATCH, value_name: name }).expect("readable")
    }

    #[test]
    fn an_entry_rewritten_comes_back_as_it_was_and_a_new_one_goes() {
        let _ = remove_apps_entry(SCRATCH_ROOT);
        let none = snapshot_apps_entry(SCRATCH).expect("read");
        assert!(none.0.is_none());
        write_apps_entry(SCRATCH, &[("DisplayName", AppsEntryValue::Text("Hexway".to_owned()))]).expect("written");
        restore_apps_entry(SCRATCH, &none).expect("put back");
        assert_eq!(snapshot_apps_entry(SCRATCH).expect("read"), none, "a fresh entry goes");

        let long = "x".repeat(3000);
        let old = [
            ("DisplayName", AppsEntryValue::Text("Hexway".to_owned())),
            ("DisplayVersion", AppsEntryValue::Text("1.0.0".to_owned())),
            ("Comments", AppsEntryValue::Text(long.clone())),
            ("NoModify", AppsEntryValue::Number(1)),
        ];
        write_apps_entry(SCRATCH, &old).expect("written");
        let before = snapshot_apps_entry(SCRATCH).expect("read");
        assert!(before.0.is_some());
        let new = [
            ("DisplayVersion", AppsEntryValue::Text("1.1.0".to_owned())),
            ("HelpLink", AppsEntryValue::Text("added".to_owned())),
        ];
        write_apps_entry(SCRATCH, &new).expect("rewritten");
        restore_apps_entry(SCRATCH, &before).expect("put back");
        assert_eq!(snapshot_apps_entry(SCRATCH).expect("read"), before);
        assert_eq!(text("DisplayVersion").as_deref(), Some("1.0.0"));
        assert_eq!(text("Comments"), Some(long), "a value past the first room");
        assert_eq!(text("HelpLink"), None, "a value the run added goes");
        remove_apps_entry(SCRATCH_ROOT).expect("scratch removed");
    }
}
