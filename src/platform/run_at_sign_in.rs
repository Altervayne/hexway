//! Starting Hexway with Windows: a value under the current user's `Run` key
//! naming Hexway's own program, quoted. The registry is the truth, read
//! fresh, so a change made elsewhere shows; the value is written only when
//! the person turns the switch on and removed when they turn it off. Where
//! the value lives is a parameter, so tests use a scratch key of their own
//! and never the real `Run` key. The value is the fallback of the sign-in
//! task (`sign_in_task.rs`), and the only entry a copy that is not the
//! installed one writes.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::program_identity::HEXWAY;

/// The room for a Task Manager twin: a flag and a time take twelve bytes.
const APPROVED_ROOM: usize = 64;

/// A value under the current user's registry: its key and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunValue {
    pub key_path: &'static str,
    pub value_name: &'static str,
}

/// Where Windows looks for what to start at sign-in.
pub const SIGN_IN_RUN: RunValue = RunValue {
    key_path: r"Software\Microsoft\Windows\CurrentVersion\Run",
    value_name: HEXWAY.run_value_name,
};

/// Task Manager's twin of the `Run` value: whether the person turned it off
/// on its Startup apps page.
pub const SIGN_IN_APPROVED: RunValue = RunValue {
    key_path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    value_name: HEXWAY.run_value_name,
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
pub(in crate::platform) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(in crate::platform) fn checked(code: WIN32_ERROR) -> Result<(), RunValueFailed> {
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

/// Whether the Task Manager twin `value` says the person turned the entry
/// off: its first byte is odd. A twin that is not there, or not read, says
/// nothing, and the entry counts as on.
pub fn turned_off(value: RunValue) -> bool {
    let (key, name) = (wide(value.key_path), wide(value.value_name));
    let mut data = [0u8; APPROVED_ROOM];
    let mut size = APPROVED_ROOM as u32;
    // SAFETY: the key and name strings outlive the call, and the buffer
    // holds `size` bytes, which the call writes at most.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && size > 0 && data[0] & 1 == 1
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

/// The command that starts `program`: its full path, quoted.
pub fn program_command(program: &Path) -> String {
    format!("\"{}\"", program.to_string_lossy())
}

/// Whether the command `value` starts `program`, and not another copy or
/// another program that took the entry's name.
pub fn starts_program(value: &str, program: &Path) -> bool {
    same_command(value, &program_command(program))
}

/// Whether two commands name the same program, quoted or not, in any case.
fn same_command(value: &str, command: &str) -> bool {
    let unquoted = |text: &str| {
        let text = text.trim();
        text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text).to_lowercase()
    };
    unquoted(value) == unquoted(command)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RunValue, read_run_value, same_command, starts_program, turned_off, wide, write_run_value};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_BINARY, RegDeleteTreeW, RegSetKeyValueW};
    use windows::core::PCWSTR;

    /// A key no one else uses, removed with everything in it at the end.
    const SCRATCH: RunValue = RunValue {
        key_path: r"Software\HexwayTestScratch\RunAtSignIn",
        value_name: "Hexway",
    };

    /// The twin's own scratch key, so the two tests never remove each
    /// other's.
    const SCRATCH_TWIN: RunValue = RunValue {
        key_path: r"Software\HexwayTestScratchTwin\RunAtSignIn",
        value_name: "Hexway",
    };

    fn remove_scratch() {
        remove_tree(r"Software\HexwayTestScratch");
    }

    fn remove_tree(root: &str) {
        let key = wide(root);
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

    fn write_twin(flag: u8) {
        let (key, name) = (wide(SCRATCH_TWIN.key_path), wide(SCRATCH_TWIN.value_name));
        let data = [flag, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        // SAFETY: the key and name strings and the data outlive the call,
        // and the size counts exactly the bytes handed over.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_BINARY.0,
                Some(data.as_ptr().cast()),
                data.len() as u32,
            )
        };
        assert!(written.is_ok(), "the scratch twin is written");
    }

    #[test]
    fn only_an_odd_first_byte_turns_the_entry_off() {
        remove_tree(r"Software\HexwayTestScratchTwin");
        assert!(!turned_off(SCRATCH_TWIN), "no twin: on");
        for flag in [1, 3, 7] {
            write_twin(flag);
            assert!(turned_off(SCRATCH_TWIN), "{flag}: turned off on the Startup apps page");
        }
        for flag in [2, 6, 0] {
            write_twin(flag);
            assert!(!turned_off(SCRATCH_TWIN), "{flag}: on");
        }
        write_run_value(SCRATCH_TWIN, Some("text")).expect("written");
        assert!(!turned_off(SCRATCH_TWIN), "a twin that is not binary says nothing");
        remove_tree(r"Software\HexwayTestScratchTwin");
    }

    #[test]
    fn only_a_value_naming_this_very_program_starts_this_hexway() {
        let installed = r#""C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe""#;
        assert!(same_command(installed, installed));
        assert!(same_command(r"c:\users\me\appdata\local\programs\hexway\HEXWAY.EXE", installed), "unquoted, any case");
        assert!(same_command(&format!("  {installed} "), installed));
        assert!(!same_command(r#""F:\Dev\hexway\target\release\hexway.exe""#, installed), "a development build");
        assert!(!same_command(&format!("{installed} --restore-shell"), installed), "another command");
        assert!(!same_command("", installed));
        let own = std::env::current_exe().expect("own path");
        let shown = own.to_string_lossy().into_owned();
        assert!(starts_program(&shown, &own) && starts_program(&format!("\"{shown}\""), &own));
        assert!(!starts_program(installed, &own));
    }
}
