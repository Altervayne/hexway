//! The Installed apps entry: a key under the current user's `Uninstall` key
//! holding the values the install record projects. Each value is set in
//! place, so the entry never disappears while it is rewritten; removing it
//! takes the key with everything in it, and an entry already gone is no
//! failure. The key is a parameter, so tests use a scratch key of their own
//! and never the real one.

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
use windows::core::PCWSTR;

// -- Crate Imports --
use crate::config::AppsEntryValue;
use crate::platform::run_at_sign_in::{RunValueFailed, checked, wide};

/// Where Windows lists Hexway among the installed apps.
pub const APPS_ENTRY_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Hexway";

/// Write `values` into the entry at `key_path`, creating it when absent.
/// Stops at the first value the registry refuses.
pub fn write_apps_entry(key_path: &str, values: &[(&str, AppsEntryValue)]) -> Result<(), RunValueFailed> {
    let key = wide(key_path);
    for (name, value) in values {
        let name = wide(name);
        let (kind, data) = match value {
            AppsEntryValue::Text(text) => {
                let units = wide(text);
                (REG_SZ.0, units.iter().flat_map(|unit| unit.to_le_bytes()).collect::<Vec<u8>>())
            }
            AppsEntryValue::Number(number) => (REG_DWORD.0, number.to_le_bytes().to_vec()),
        };
        // SAFETY: the key, name and data outlive the call, and the size is
        // exactly the bytes handed over, a string's null included.
        checked(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                kind,
                Some(data.as_ptr().cast()),
                data.len() as u32,
            )
        })?;
    }
    Ok(())
}

/// Remove the entry at `key_path` with everything in it.
pub fn remove_apps_entry(key_path: &str) -> Result<(), RunValueFailed> {
    let key = wide(key_path);
    // SAFETY: the key string outlives the call.
    let removed = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) };
    if removed == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    checked(removed)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{remove_apps_entry, write_apps_entry};
    use crate::config::AppsEntryValue;
    use crate::platform::run_at_sign_in::{RunValue, read_run_value, wide};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::PCWSTR;

    /// A key no one else uses, apart from the `Run` tests' own.
    const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchAppsEntry";
    const SCRATCH: &str = r"Software\HexwayTestScratchAppsEntry\Hexway";

    fn text(name: &'static str) -> Option<String> {
        read_run_value(RunValue { key_path: SCRATCH, value_name: name }).expect("readable")
    }

    fn number(name: &str) -> Option<u32> {
        let (key, name) = (wide(SCRATCH), wide(name));
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: the strings outlive the call; a DWORD is written into
        // `value`, four bytes.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut value as *mut u32).cast()),
                Some(&mut size),
            )
        };
        read.is_ok().then_some(value)
    }

    #[test]
    fn an_entry_written_reads_back_and_a_removed_one_is_gone_twice_over() {
        let _ = remove_apps_entry(SCRATCH_ROOT);
        let values = [
            ("DisplayName", AppsEntryValue::Text("Hexway".to_owned())),
            ("UninstallString", AppsEntryValue::Text(r#""C:\Programs\Hexway\hexway.exe" --uninstall"#.to_owned())),
            ("EstimatedSize", AppsEntryValue::Number(8955)),
            ("NoModify", AppsEntryValue::Number(1)),
        ];
        write_apps_entry(SCRATCH, &values).expect("written");
        assert_eq!(text("DisplayName").as_deref(), Some("Hexway"));
        assert_eq!(text("UninstallString").as_deref(), Some(r#""C:\Programs\Hexway\hexway.exe" --uninstall"#));
        assert_eq!(number("EstimatedSize"), Some(8955));
        assert_eq!(number("NoModify"), Some(1));
        write_apps_entry(SCRATCH, &[("DisplayName", AppsEntryValue::Text("Hexway 2".to_owned()))]).expect("rewritten");
        assert_eq!(text("DisplayName").as_deref(), Some("Hexway 2"));
        assert_eq!(number("EstimatedSize"), Some(8955), "a rewrite sets values in place");
        remove_apps_entry(SCRATCH).expect("removed");
        assert_eq!(text("DisplayName"), None);
        assert_eq!(remove_apps_entry(SCRATCH), Ok(()), "removing twice is fine");
        remove_apps_entry(SCRATCH_ROOT).expect("scratch removed");
    }
}
