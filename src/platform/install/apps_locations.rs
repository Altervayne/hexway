//! What the Installed apps list says about where programs live: the values of
//! Hexway's own entry, which are only hints for finding an install, and the
//! folder every other program's entry names, so Hexway never goes inside
//! another program's folder, where that program's uninstaller could take it
//! along. Read only; a key or value that cannot be read is left out.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::core::{PCWSTR, PWSTR};

// -- Crate Imports --
use crate::platform::run_at_sign_in::wide;

/// Where Windows keeps the Installed apps entries, for this account and for
/// every account, 64-bit and 32-bit.
const UNINSTALL_KEYS: [(HKEY, &str); 3] = [
    (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
];

/// The value every entry names its folder in, and its uninstall command.
const INSTALL_LOCATION: &str = "InstallLocation";
const UNINSTALL_STRING: &str = "UninstallString";
/// The name of Hexway's own entry under each key.
const HEXWAY_ENTRY: &str = "Hexway";
/// A key name's room: registry key names stop at 255 characters.
const KEY_NAME_ROOM: usize = 256;

/// The text value `name` of the key `key_path` under `root`.
fn read_text(root: HKEY, key_path: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key_path), wide(name));
    let mut size = 0u32;
    // SAFETY: the strings outlive the calls; the first reports the size, the
    // second writes at most that many bytes into a buffer of that many.
    unsafe {
        let probed = RegGetValueW(root, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, None, Some(&mut size));
        if probed != ERROR_SUCCESS {
            return None;
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let read = RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        );
        if read != ERROR_SUCCESS {
            return None;
        }
        let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..length]))
    }
}

/// The folder Hexway's own Installed apps entry, under `key_path` in this
/// account's hive (`APPS_ENTRY_KEY` on this PC), names, as written.
pub fn apps_entry_location(key_path: &str) -> Option<String> {
    read_text(HKEY_CURRENT_USER, key_path, INSTALL_LOCATION)
}

/// The command Hexway's own Installed apps entry, under `key_path`,
/// uninstalls with.
pub fn apps_entry_uninstall_command(key_path: &str) -> Option<String> {
    read_text(HKEY_CURRENT_USER, key_path, UNINSTALL_STRING)
}

/// The folder each other program's Installed apps entry names, as written.
pub fn installed_program_locations() -> Vec<String> {
    let mut locations = Vec::new();
    for (root, path) in UNINSTALL_KEYS {
        for entry in subkeys(root, path).into_iter().filter(|entry| !entry.eq_ignore_ascii_case(HEXWAY_ENTRY)) {
            let location = read_text(root, &format!(r"{path}\{entry}"), INSTALL_LOCATION);
            locations.extend(location.map(|text| text.trim().trim_matches('"').to_owned()).filter(|text| !text.is_empty()));
        }
    }
    locations
}

/// The names of the keys directly under `path`.
fn subkeys(root: HKEY, path: &str) -> Vec<String> {
    let path = wide(path);
    let mut key = HKEY::default();
    // SAFETY: a NUL-terminated path that outlives the call; `key` is written
    // only on success and closed below.
    if unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut name = vec![0u16; KEY_NAME_ROOM];
    for index in 0.. {
        let mut length = KEY_NAME_ROOM as u32;
        // SAFETY: an open key; the name buffer holds the length handed over,
        // and the length is written back.
        let read = unsafe { RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None) };
        if read == ERROR_NO_MORE_ITEMS {
            break;
        }
        if read == ERROR_SUCCESS {
            names.push(String::from_utf16_lossy(&name[..length as usize]));
        }
    }
    // SAFETY: closes the key opened above, once.
    unsafe {
        let _ = RegCloseKey(key);
    }
    names
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{read_text, subkeys};
    use crate::config::AppsEntryValue;
    use crate::platform::install::apps_entry::{remove_apps_entry, write_apps_entry};
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    /// A key no one else uses, apart from this file's own tests.
    const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchAppsLocations";

    #[test]
    fn a_scratch_entry_s_folder_and_its_neighbours_read_back() {
        let _ = remove_apps_entry(SCRATCH_ROOT);
        let entry = format!(r"{SCRATCH_ROOT}\Other");
        let location = [("InstallLocation", AppsEntryValue::Text(r"D:\Tools\Other".to_owned()))];
        write_apps_entry(&entry, &location).expect("written");
        write_apps_entry(&format!(r"{SCRATCH_ROOT}\Empty"), &[("DisplayName", AppsEntryValue::Text("x".to_owned()))])
            .expect("written");
        assert_eq!(read_text(HKEY_CURRENT_USER, &entry, "InstallLocation").as_deref(), Some(r"D:\Tools\Other"));
        assert_eq!(read_text(HKEY_CURRENT_USER, &entry, "Missing"), None);
        let mut names = subkeys(HKEY_CURRENT_USER, SCRATCH_ROOT);
        names.sort();
        assert_eq!(names, ["Empty", "Other"]);
        remove_apps_entry(SCRATCH_ROOT).expect("scratch removed");
        assert!(subkeys(HKEY_CURRENT_USER, SCRATCH_ROOT).is_empty());
    }
}
