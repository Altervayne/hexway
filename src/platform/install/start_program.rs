//! Starting the installed Hexway from Setup, or the uninstaller's finisher
//! from the uninstaller: a plain process creation, so
//! nothing pumps while it starts, in its own folder, out of any job Setup
//! runs in, so a job that ends its members with Setup cannot end a Hexway
//! that holds the taskbar. A job can refuse the breakaway, as the one the
//! Task Scheduler runs a program in may: the program is then started as
//! Explorer's (`start_from_shell.rs`), outside that job all the same, never
//! inside it. Both that job and the file's own permissions answer "access
//! denied", so the file is opened as a start would open it to tell them
//! apart. A refusal keeps Windows' error code.

// -- Std Imports --
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

// -- Windows Imports --
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_VIRUS_DELETED, ERROR_VIRUS_INFECTED,
};
use windows::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;

// -- Crate Imports --
use super::start_from_shell::{ShellStartRefused, shell_process, start_as_child_of};

/// Why Hexway did not start, with Windows' error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    /// The job Setup runs in does not let a process leave it, and no
    /// Explorer could start it instead.
    Breakaway(u32),
    /// The program is gone, or an antivirus set it aside.
    Missing(u32),
    /// Windows, an antivirus or the file's permissions refused to run it.
    Blocked(u32),
}

/// Start `program` in `folder`, outside Setup's job. Returns its process id.
pub fn start_program(program: &Path, folder: &Path) -> Result<u32, StartRefused> {
    start_program_with(program, folder, &[])
}

/// Start `program` in `folder` with `arguments`, outside Setup's job.
/// Returns its process id.
pub fn start_program_with(program: &Path, folder: &Path, arguments: &[OsString]) -> Result<u32, StartRefused> {
    start_or_from_shell(program, folder, arguments, shell_process)
}

/// Start `program` as `start_program_with` does, `shell` naming the Explorer
/// that stands in as its parent when the job lets nothing leave.
pub(super) fn start_or_from_shell(
    program: &Path,
    folder: &Path,
    arguments: &[OsString],
    shell: impl FnOnce() -> Option<u32>,
) -> Result<u32, StartRefused> {
    // A job that refuses the breakaway refuses before the file is looked
    // for, so a missing program is told apart first.
    if !program.is_file() {
        return Err(StartRefused::Missing(ERROR_FILE_NOT_FOUND.0));
    }
    let started = Command::new(program)
        .args(arguments)
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_BREAKAWAY_FROM_JOB.0)
        .spawn();
    let refused = match started {
        Ok(child) => return Ok(child.id()),
        Err(error) => refusal_of(error.raw_os_error().unwrap_or(0) as u32, || opens_to_run(program)),
    };
    if !matches!(refused, StartRefused::Breakaway(_)) {
        return Err(refused);
    }
    start_as_child_of(shell(), program, folder, arguments).map_err(|refused| match refused {
        ShellStartRefused::NoParent(code) => StartRefused::Breakaway(code),
        // No job stands in the way there: the refusal is the program's.
        ShellStartRefused::Program(code) => refusal_of(code, || false),
    })
}

/// What the error code a failed start gave means; `opens_to_run` tells a
/// job's refusal from the file's own.
fn refusal_of(code: u32, opens_to_run: impl FnOnce() -> bool) -> StartRefused {
    match code {
        _ if code == ERROR_ACCESS_DENIED.0 && opens_to_run() => StartRefused::Breakaway(code),
        _ if [ERROR_FILE_NOT_FOUND.0, ERROR_PATH_NOT_FOUND.0, ERROR_VIRUS_INFECTED.0, ERROR_VIRUS_DELETED.0]
            .contains(&code) =>
        {
            StartRefused::Missing(code)
        }
        _ => StartRefused::Blocked(code),
    }
}

/// Whether `program` opens for reading and running, as a start opens it.
fn opens_to_run(program: &Path) -> bool {
    OpenOptions::new()
        .access_mode(FILE_GENERIC_READ.0 | FILE_GENERIC_EXECUTE.0)
        .open(program)
        .is_ok()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartRefused, opens_to_run, refusal_of, start_program};

    #[test]
    fn each_failure_is_named_for_what_the_person_can_do() {
        assert_eq!(refusal_of(5, || true), StartRefused::Breakaway(5), "the file runs: the job refused");
        assert_eq!(refusal_of(5, || false), StartRefused::Blocked(5), "the file's permissions refused");
        assert_eq!(refusal_of(2, || true), StartRefused::Missing(2));
        assert_eq!(refusal_of(225, || true), StartRefused::Missing(225), "an antivirus set it aside");
        assert_eq!(refusal_of(4551, || true), StartRefused::Blocked(4551), "Smart App Control");
        assert_eq!(refusal_of(0, || true), StartRefused::Blocked(0));
    }

    #[test]
    fn a_program_that_is_not_there_is_missing() {
        let folder = std::env::temp_dir();
        let missing = folder.join(format!("hexway-start-missing-{}.exe", std::process::id()));
        assert_eq!(start_program(&missing, &folder), Err(StartRefused::Missing(2)));
        assert!(!opens_to_run(&missing));
    }

    #[test]
    fn a_plain_file_opens_to_run() {
        let file = std::env::temp_dir().join(format!("hexway-start-opens-{}.bin", std::process::id()));
        std::fs::write(&file, b"scratch").expect("scratch written");
        assert!(opens_to_run(&file));
        let _ = std::fs::remove_file(&file);
    }
}
