//! Launching, behind one safe function. A launch arrives as a request whose
//! arguments stay separate until this boundary: the shell route joins them with
//! a quoter that follows the Microsoft C runtime rules, and the hidden route
//! hands them to `std::process::Command`, which quotes them itself. `%VAR%`
//! references in the target and the folder expand here, at use. Called on the
//! launcher worker, never on the UI thread: `ShellExecuteExW` can block for as
//! long as the target takes to resolve.

// -- Std Imports --
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::environment::expand_environment_variables;
use super::most_recent_error_code;

// ###########
// # Request #
// ###########

/// How a launched program shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchWindow {
    /// Through the shell, the way a double-click opens it.
    Normal,
    /// A program run with no window and no console, its standard streams
    /// closed, so nothing it prints reaches Hexway's terminal.
    Hidden,
    /// Through the shell, as administrator: Windows asks first.
    Elevated,
    /// A program in a console window of its own, never Hexway's.
    Terminal,
}

/// One launch: what to open, its arguments, the folder it starts in, and how
/// it shows. The target and the folder may hold `%VAR%` references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRequest {
    pub target: String,
    pub arguments: Vec<String>,
    pub directory: Option<String>,
    pub window: LaunchWindow,
}

impl LaunchRequest {
    /// Open `target` through the shell, with no arguments.
    pub fn open(target: impl Into<String>) -> LaunchRequest {
        LaunchRequest {
            target: target.into(),
            arguments: Vec::new(),
            directory: None,
            window: LaunchWindow::Normal,
        }
    }
}

/// What a launch did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    Launched,
    /// The shell's or the system's error code. A cancelled elevation prompt
    /// is 1223.
    Failed {
        code: u32,
    },
}

// ##########
// # Launch #
// ##########

/// Run one launch request and report what happened.
pub fn launch(request: &LaunchRequest) -> LaunchOutcome {
    let target = expand_environment_variables(request.target.trim());
    if target.is_empty() {
        return LaunchOutcome::Failed {
            code: ERROR_FILE_NOT_FOUND.0,
        };
    }
    let directory = request
        .directory
        .as_deref()
        .map(expand_environment_variables)
        .filter(|directory| !directory.trim().is_empty());
    match request.window {
        LaunchWindow::Normal => launch_through_shell(
            &target,
            &request.arguments,
            directory.as_deref(),
            w!("open"),
        ),
        LaunchWindow::Elevated => launch_through_shell(
            &target,
            &request.arguments,
            directory.as_deref(),
            w!("runas"),
        ),
        LaunchWindow::Hidden => {
            match hidden_command(&target, &request.arguments, directory.as_deref()).spawn() {
                Ok(_child) => LaunchOutcome::Launched,
                Err(error) => spawn_failure(&error),
            }
        }
        LaunchWindow::Terminal => {
            let mut command = Command::new(&target);
            command
                .args(&request.arguments)
                .creation_flags(CREATE_NEW_CONSOLE.0);
            if let Some(directory) = &directory {
                command.current_dir(directory);
            }
            match command.spawn() {
                Ok(_child) => LaunchOutcome::Launched,
                Err(error) => spawn_failure(&error),
            }
        }
    }
}

// ###############
// # Hidden runs #
// ###############

/// A program run hidden whose exit is watched.
pub struct HiddenProcess {
    child: Child,
}

/// How a watched hidden program ended, or that it has not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenExit {
    Exited(i32),
    StillRunning,
}

impl HiddenProcess {
    /// Wait up to `timeout` for the program to end.
    pub fn wait(&mut self, timeout: Duration) -> HiddenExit {
        let milliseconds = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
        let handle = HANDLE(self.child.as_raw_handle());
        // SAFETY: the handle is the child's own process handle, open for as
        // long as `self.child` lives, which outlasts the wait.
        let waited = unsafe { WaitForSingleObject(handle, milliseconds) };
        if waited != WAIT_OBJECT_0 {
            return HiddenExit::StillRunning;
        }
        match self.child.try_wait() {
            Ok(Some(status)) => HiddenExit::Exited(status.code().unwrap_or(-1)),
            _ => HiddenExit::StillRunning,
        }
    }
}

/// Start a hidden run (the request's window is ignored) and keep its process,
/// so its exit code can be read. Fails with the system's error code.
pub fn launch_hidden_watched(request: &LaunchRequest) -> Result<HiddenProcess, u32> {
    let target = expand_environment_variables(request.target.trim());
    let directory = request
        .directory
        .as_deref()
        .map(expand_environment_variables)
        .filter(|directory| !directory.trim().is_empty());
    hidden_command(&target, &request.arguments, directory.as_deref())
        .spawn()
        .map(|child| HiddenProcess { child })
        .map_err(|error| match spawn_failure(&error) {
            LaunchOutcome::Failed { code } => code,
            LaunchOutcome::Launched => ERROR_FILE_NOT_FOUND.0,
        })
}

fn spawn_failure(error: &std::io::Error) -> LaunchOutcome {
    LaunchOutcome::Failed {
        code: error
            .raw_os_error()
            .map_or(ERROR_FILE_NOT_FOUND.0, |code| code as u32),
    }
}

/// Open a target through the shell, resolved through file associations,
/// `App Paths`, and `PATH` as the shell resolves them, with `verb`: `open`,
/// or `runas` for an elevated launch Windows asks about first. The shell's
/// own error box is suppressed.
fn launch_through_shell(
    target: &str,
    arguments: &[String],
    directory: Option<&str>,
    verb: PCWSTR,
) -> LaunchOutcome {
    let file_wide = wide(target);
    let parameters = quote_arguments(arguments);
    let parameters_wide = wide(&parameters);
    let directory_wide = directory.map(wide);
    let mut execute_info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // `NOASYNC` is the documented choice on a thread that does not pump
        // messages after the call returns.
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpVerb: verb,
        lpFile: PCWSTR(file_wide.as_ptr()),
        lpParameters: if parameters.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(parameters_wide.as_ptr())
        },
        lpDirectory: directory_wide
            .as_ref()
            .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `execute_info` is correctly sized; every string it points to is a
    // NUL-terminated wide string that outlives the call, and the owner window is
    // null. On failure the shell sets the thread's last-error.
    match unsafe { ShellExecuteExW(&mut execute_info) } {
        Ok(()) => LaunchOutcome::Launched,
        Err(_) => LaunchOutcome::Failed {
            code: most_recent_error_code(),
        },
    }
}

/// A program with no window and closed standard streams. Without the closed
/// streams a console program would inherit Hexway's own and print into the
/// terminal Hexway was started from.
fn hidden_command(program: &str, arguments: &[String], directory: Option<&str>) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(directory) = directory {
        command.current_dir(directory);
    }
    command
}

/// NUL-terminated UTF-16.
fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

// ##########
// # Quoter #
// ##########

/// Join arguments into one command line that the Microsoft C runtime splits
/// back into the same arguments: an argument is quoted when it is empty or holds
/// a space or a tab, a quote inside it is escaped, and backslashes are doubled
/// only where a quote follows them.
pub(super) fn quote_arguments(arguments: &[String]) -> String {
    let mut line = String::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        let quoted = argument.is_empty() || argument.contains([' ', '\t']);
        if quoted {
            line.push('"');
        }
        let mut backslashes = 0;
        for character in argument.chars() {
            if character == '\\' {
                backslashes += 1;
            } else {
                if character == '"' {
                    line.extend(std::iter::repeat_n('\\', backslashes + 1));
                }
                backslashes = 0;
            }
            line.push(character);
        }
        if quoted {
            line.extend(std::iter::repeat_n('\\', backslashes));
            line.push('"');
        }
    }
    line
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::quote_arguments;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    use windows::core::PCWSTR;

    fn quoted(arguments: &[&str]) -> String {
        let owned: Vec<String> = arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        quote_arguments(&owned)
    }

    #[test]
    fn plain_arguments_are_joined_as_they_are() {
        assert_eq!(quoted(&["/r", "/t", "0"]), "/r /t 0");
        assert_eq!(quoted(&[]), "");
        assert_eq!(quoted(&[r"a\\b"]), r"a\\b");
    }

    #[test]
    fn the_documented_examples_round_trip() {
        // The inverses of the parsing table in the C runtime's documentation.
        assert_eq!(quoted(&["a b c", "d", "e"]), r#""a b c" d e"#);
        assert_eq!(quoted(&[r#"ab"c"#, "\\", "d"]), r#"ab\"c \ d"#);
        assert_eq!(quoted(&[r"a\\\b", "de fg", "h"]), r#"a\\\b "de fg" h"#);
        assert_eq!(quoted(&[r#"a\"b"#, "c", "d"]), r#"a\\\"b c d"#);
        assert_eq!(quoted(&[r"a\\b c", "d", "e"]), r#""a\\b c" d e"#);
    }

    #[test]
    fn empty_arguments_and_trailing_backslashes_survive_quoting() {
        assert_eq!(quoted(&["", "x"]), r#""" x"#);
        assert_eq!(quoted(&[r"C:\Program Files\"]), r#""C:\Program Files\\""#);
        assert_eq!(quoted(&["tab\there"]), "\"tab\there\"");
    }

    /// The arguments Windows splits `line` into, after a program name.
    fn split_by_windows(line: &str) -> Vec<String> {
        let full: Vec<u16> = format!("program.exe {line}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut count = 0i32;
        // SAFETY: `full` is NUL-terminated and outlives the call; the returned
        // array is read within its count, then freed once.
        unsafe {
            let arguments = CommandLineToArgvW(PCWSTR(full.as_ptr()), &mut count);
            assert!(!arguments.is_null());
            let split = (1..count as usize)
                .map(|index| String::from_utf16_lossy((*arguments.add(index)).as_wide()))
                .collect();
            LocalFree(Some(HLOCAL(arguments.cast())));
            split
        }
    }

    #[test]
    fn random_arguments_round_trip_through_the_windows_splitter() {
        let alphabet = ['a', ' ', '\t', '"', '\\', '\u{E9}', 'b', '\n'];
        let mut seed = 0x9E37_79B9_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize
        };
        for _ in 0..20_000 {
            let arguments: Vec<String> = (0..1 + next() % 4)
                .map(|_| {
                    (0..next() % 7)
                        .map(|_| alphabet[next() % alphabet.len()])
                        .collect()
                })
                .collect();
            let line = quote_arguments(&arguments);
            assert_eq!(split_by_windows(&line), arguments, "{line:?}");
        }
    }
}
