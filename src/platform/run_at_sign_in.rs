//! Starting Hexway with Windows: a value under the current user's `Run` key
//! naming Hexway's own program, quoted. The registry is the truth, read
//! fresh, so a change made elsewhere shows; the value is written only when
//! the person turns the switch on and removed when they turn it off. Where
//! the value lives is a parameter, so tests use a scratch key of their own
//! and never the real `Run` key.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::PCWSTR;

/// A value under the current user's registry: its key and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunValue {
    pub key_path: &'static str,
    pub value_name: &'static str,
}

/// Where Windows looks for what to start at sign-in.
pub const SIGN_IN_RUN: RunValue = RunValue {
    key_path: r"Software\Microsoft\Windows\CurrentVersion\Run",
    value_name: "Hexway",
};

/// Why the value could not be read or changed, with its error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunValueFailed(pub u32);

impl std::fmt::Display for RunValueFailed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "the registry refused (win32 error 0x{:08X})",
            self.0
        )
    }
}

/// A null-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn checked(code: WIN32_ERROR) -> Result<(), RunValueFailed> {
    if code.is_ok() {
        Ok(())
    } else {
        Err(RunValueFailed(code.0))
    }
}

/// The command `value` holds, or `None` when it is not there.
pub fn read_run_value(value: RunValue) -> Result<Option<String>, RunValueFailed> {
    let (key, name) = (wide(value.key_path), wide(value.value_name));
    let mut size: u32 = 0;
    // SAFETY: the key and name strings outlive the calls; the first call
    // only reports the size, and the second writes at most `size` bytes into
    // a buffer of that many.
    unsafe {
        let probed = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        );
        if probed == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        checked(probed)?;
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        checked(RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        ))?;
        let length = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..length])))
    }
}

/// Write `command` as `value`, or remove `value` when `command` is `None`.
/// Removing a value that is not there succeeds.
pub fn write_run_value(value: RunValue, command: Option<&str>) -> Result<(), RunValueFailed> {
    let (key, name) = (wide(value.key_path), wide(value.value_name));
    // SAFETY: the key, name and data strings outlive the calls, and the
    // data size counts exactly the UTF-16 units handed over, its null
    // included.
    unsafe {
        match command {
            Some(command) => {
                let data = wide(command);
                checked(RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(name.as_ptr()),
                    REG_SZ.0,
                    Some(data.as_ptr().cast()),
                    (data.len() * 2) as u32,
                ))
            }
            None => {
                let removed = RegDeleteKeyValueW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(name.as_ptr()),
                );
                if removed == ERROR_FILE_NOT_FOUND {
                    return Ok(());
                }
                checked(removed)
            }
        }
    }
}

/// The command that starts this Hexway: its program's full path, quoted.
pub fn hexway_command() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", program.to_string_lossy()))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RunValue, read_run_value, write_run_value};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    use windows::core::PCWSTR;

    /// A key no one else uses, removed with everything in it at the end.
    const SCRATCH: RunValue = RunValue {
        key_path: r"Software\HexwayTestScratch\RunAtSignIn",
        value_name: "Hexway",
    };

    fn remove_scratch() {
        let key: Vec<u16> = r"Software\HexwayTestScratch"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: the key string outlives the call.
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()));
        }
    }

    #[test]
    fn a_value_written_reads_back_and_a_removed_one_reads_as_none() {
        remove_scratch();
        assert_eq!(read_run_value(SCRATCH), Ok(None));
        let command = r#""C:\Program Files\Hexway\hexway.exe""#;
        write_run_value(SCRATCH, Some(command)).expect("written");
        assert_eq!(read_run_value(SCRATCH), Ok(Some(command.to_owned())));
        write_run_value(SCRATCH, None).expect("removed");
        assert_eq!(read_run_value(SCRATCH), Ok(None));
        assert_eq!(
            write_run_value(SCRATCH, None),
            Ok(()),
            "removing twice is fine"
        );
        remove_scratch();
    }
}
