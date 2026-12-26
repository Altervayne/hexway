//! Launching, behind one safe function. A launch arrives as a request whose
//! arguments stay separate until this boundary: the shell route joins them with
//! a quoter that follows the Microsoft C runtime rules (a request may carry its
//! own quotes instead, for a program that parses its own line), and the hidden route
//! hands them to `std::process::Command`, which quotes them itself. `%VAR%`
//! references in the target and the folder expand here, at use, after the
//! process's variables are brought up to date. Called on a worker, never on the
//! UI thread: `ShellExecuteExW` can block for as long as the target takes to
//! resolve.

// -- Std Imports --
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, GetProcessId, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::argument_quoter::shell_parameters;
use super::foreign::grant_foreground;
use super::launch_environment::refresh_launch_environment;
use super::most_recent_error_code;
use crate::config::expand_environment_variables;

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
/// it shows. The target, unless `literal`, and the folder may hold `%VAR%`
/// references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRequest {
    pub target: String,
    pub arguments: Vec<String>,
    /// The shell route joins the arguments with a space as they are, with no
    /// quoting, for a program that parses its own command line (Explorer's
    /// `/select,"path"`). Each argument then carries its own quotes.
    pub verbatim_arguments: bool,
    pub directory: Option<String>,
    pub window: LaunchWindow,
    /// The target is a link or a file's path as it is: nothing in it is a
    /// variable, and the file has to be there.
    pub literal: bool,
}

impl LaunchRequest {
    /// Open `target` through the shell, with no arguments.
    pub fn open(target: impl Into<String>) -> LaunchRequest {
        LaunchRequest {
            target: target.into(),
            arguments: Vec::new(),
            verbatim_arguments: false,
            directory: None,
            window: LaunchWindow::Normal,
            literal: false,
        }
    }
}

/// What a launch did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// Started; with the new process's id, or `None` when the shell handed
    /// the request to a process already running.
    Launched { process_id: Option<u32> },
    /// The shell's or the system's error code. A cancelled elevation prompt
    /// is 1223.
    Failed { code: u32 },
}

// ##########
// # Launch #
// ##########

/// Run one launch request and report what happened.
pub fn launch(request: &LaunchRequest) -> LaunchOutcome {
    let (target, directory) = resolve(request);
    if target.is_empty() {
        return LaunchOutcome::Failed {
            code: ERROR_FILE_NOT_FOUND.0,
        };
    }
    match request.window {
        LaunchWindow::Normal | LaunchWindow::Elevated => {
            let verb = if request.window == LaunchWindow::Elevated { w!("runas") } else { w!("open") };
            launch_through_shell(&target, &shell_parameters(request), directory.as_deref(), verb)
        }
        LaunchWindow::Hidden => {
            match hidden_command(&target, &request.arguments, directory.as_deref()).spawn() {
                Ok(child) => LaunchOutcome::Launched {
                    process_id: Some(child.id()),
                },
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
                Ok(child) => LaunchOutcome::Launched {
                    process_id: Some(child.id()),
                },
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
    let (target, directory) = resolve(request);
    hidden_command(&target, &request.arguments, directory.as_deref())
        .spawn()
        .map(|child| HiddenProcess { child })
        .map_err(|error| match spawn_failure(&error) {
            LaunchOutcome::Failed { code } => code,
            LaunchOutcome::Launched { .. } => ERROR_FILE_NOT_FOUND.0,
        })
}

/// The target and the folder to start in, expanded with the variables Windows
/// holds now, which the launched program then inherits.
fn resolve(request: &LaunchRequest) -> (String, Option<String>) {
    refresh_launch_environment();
    let directory = request.directory.as_deref().map(expand_environment_variables).filter(|directory| !directory.trim().is_empty());
    let target = if request.literal { request.target.clone() } else { expand_environment_variables(request.target.trim()) };
    (target, directory)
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
    parameters: &str,
    directory: Option<&str>,
    verb: PCWSTR,
) -> LaunchOutcome {
    let file_wide = wide(target);
    let parameters_wide = wide(parameters);
    let directory_wide = directory.map(wide);
    let mut execute_info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // `NOASYNC` is the documented choice on a thread that does not pump
        // messages after the call returns. The process handle names the new
        // process, so it may bring its window forward.
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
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
        Ok(()) => LaunchOutcome::Launched {
            process_id: take_launched_process(execute_info.hProcess, target),
        },
        Err(_) => LaunchOutcome::Failed {
            code: most_recent_error_code(),
        },
    }
}

/// The id of the process a shell launch started, allowed to take the
/// foreground so its first window can come forward; the handle is closed
/// here, with `target` named in the trace. `None` when
/// the shell handed the launch to a running process.
fn take_launched_process(process: HANDLE, target: &str) -> Option<u32> {
    if process.is_invalid() || process.0.is_null() {
        return None;
    }
    // SAFETY: the handle the shell returned for this launch, read and closed
    // once.
    let process_id = unsafe {
        let process_id = GetProcessId(process);
        let _ = CloseHandle(process);
        process_id
    };
    if process_id == 0 {
        return None;
    }
    // The grant names that one process; the trace says how it went.
    grant_foreground(process_id, "launched process", target);
    Some(process_id)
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
