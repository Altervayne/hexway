//! What still runs from the install folder as a run comes to its swap, found
//! by each process's own program rather than by a window: a Hexway in another
//! session of this account shows none here, and renaming over a running
//! program succeeds, so the swap would never tell. One whose path Windows keeps
//! back, another account's say, is told by the file itself: Windows lets nobody
//! open for writing a program that runs. A file that opens so runs nowhere; one
//! that does not may be running, and is said as that.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::setup_report::SetupReport;
use super::steps::LeftRunning;
use crate::app::install_folder::resolved_folder;
use crate::config::{HEXWAY_PROGRAM, MODULE_PROGRAMS};
use crate::platform::{ProgramProcess, processes_named};

/// How long a program that ends by itself is given, look by look.
const PATIENCE: [Duration; 8] = [Duration::from_millis(250); 8];

/// What still runs from `folder`; `patient` gives what is ending a moment.
pub(super) fn left_running(folder: &Path, patient: bool, report: &SetupReport) -> LeftRunning {
    let modules = MODULE_PROGRAMS.iter().filter_map(|module| module.file);
    let names: Vec<&str> = std::iter::once(HEXWAY_PROGRAM).chain(modules).collect();
    let mut pauses = PATIENCE.iter().take(if patient { PATIENCE.len() } else { 0 });
    loop {
        let seen = processes_named(&names);
        let (left, lines) = come_to(seen.as_deref(), &names, folder, writable);
        match pauses.next() {
            Some(pause) if left != LeftRunning::Nothing => std::thread::sleep(*pause),
            _ => {
                lines.into_iter().for_each(|line| report.note(line));
                return left;
            }
        }
    }
}

/// What the processes `seen` under `names` come to for `folder`, with what the
/// report says of each; `None` when Windows did not list them. `free` tells a
/// file no process runs from.
fn come_to(
    seen: Option<&[ProgramProcess]>,
    names: &[&str],
    folder: &Path,
    free: impl Fn(&Path) -> bool,
) -> (LeftRunning, Vec<String>) {
    let mut lines = Vec::new();
    let found: Vec<&ProgramProcess> = seen.unwrap_or_default().iter().filter(|process| runs_from(process, folder)).collect();
    for process in &found {
        let line = if process.here { "hexway: still running" } else { "hexway: still running in another session" };
        lines.push(format!("{line}: {}", process.name));
    }
    let left = sorted(&found);
    if left != LeftRunning::Nothing {
        return (left, lines);
    }
    let in_doubt = |name: &&&str| match seen {
        Some(seen) => seen.iter().any(|process| process.program.is_none() && process.name.eq_ignore_ascii_case(name)),
        None => true,
    };
    for name in names.iter().filter(in_doubt).filter(|name| !free(&folder.join(name))) {
        lines.push(format!("hexway: maybe still running, Windows does not say: {name}"));
    }
    (if lines.is_empty() { LeftRunning::Nothing } else { LeftRunning::Unknown }, lines)
}

/// Whether the program at `path` opens for writing, which Windows refuses
/// while any process runs it, or is not there. Nothing is written.
fn writable(path: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(_) => true,
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
}

/// Whether `process` runs a program inside `folder`, both as written and as
/// the file system resolves them.
fn runs_from(process: &ProgramProcess, folder: &Path) -> bool {
    let Some(program) = &process.program else {
        return false;
    };
    let inside = |program: &Path, folder: &Path| {
        let lower = |path: &Path| path.to_string_lossy().to_lowercase();
        Path::new(&lower(program)).starts_with(lower(folder))
    };
    let resolved = || Some(inside(&resolved_folder(program)?, &resolved_folder(folder)?));
    inside(program, folder) || resolved().unwrap_or(false)
}

/// What `found` comes to: another session is said first, since only the
/// person can close that one.
fn sorted(found: &[&ProgramProcess]) -> LeftRunning {
    if found.iter().any(|process| !process.here) {
        LeftRunning::OtherSession
    } else if found.is_empty() {
        LeftRunning::Nothing
    } else {
        LeftRunning::Here
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LeftRunning, ProgramProcess, come_to, runs_from, sorted, writable};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use std::path::Path;

    #[test]
    fn only_a_program_inside_the_folder_counts_in_any_case_and_another_session_first() {
        let process = |program: &str, here| ProgramProcess { name: "hexway.exe".to_owned(), program: Some(program.into()), here };
        let folder = Path::new(r"C:\Users\Me\Programs\Hexway");
        assert!(runs_from(&process(r"c:\users\me\programs\HEXWAY\hexway.exe", true), folder));
        assert!(!runs_from(&process(r"C:\Users\Me\Programs\Hexway 2\hexway.exe", true), folder), "a name that begins alike");
        assert!(!runs_from(&process(r"F:\Dev\hexway\target\debug\hexway.exe", true), folder), "a copy elsewhere");
        let (here, there) = (process("a", true), process("b", false));
        assert_eq!(sorted(&[]), LeftRunning::Nothing);
        assert_eq!(sorted(&[&here]), LeftRunning::Here);
        assert_eq!(sorted(&[&here, &there]), LeftRunning::OtherSession);
    }

    #[test]
    fn a_program_windows_keeps_back_counts_only_when_its_file_is_in_use() {
        let folder = Path::new(r"C:\Hexway");
        let names = ["hexway.exe", "hexpick.exe"];
        let hidden = [ProgramProcess { name: "HEXWAY.exe".to_owned(), program: None, here: false }];
        let left = |seen: Option<&[ProgramProcess]>, free: fn(&Path) -> bool| come_to(seen, &names, folder, free).0;
        assert_eq!(left(Some(&hidden), |_| false), LeftRunning::Unknown);
        assert_eq!(left(Some(&hidden), |_| true), LeftRunning::Nothing, "another account's own copy");
        assert_eq!(left(Some(&hidden), |path| path.ends_with("hexway.exe")), LeftRunning::Nothing, "its own file alone");
        assert_eq!(left(Some(&[]), |_| false), LeftRunning::Nothing, "listed, and none there");
        assert_eq!(left(None, |_| false), LeftRunning::Unknown, "no list is not an empty one");
        assert_eq!(left(None, |_| true), LeftRunning::Nothing);
    }

    #[test]
    fn windows_refuses_to_open_a_program_that_runs_for_writing() {
        let scratch = ScratchFolder::new("left_running_writable");
        let program = scratch.path.join("waits.exe");
        let system = std::env::var_os("ComSpec").expect("a command prompt");
        std::fs::copy(system, &program).expect("scratch");
        assert!(writable(&program) && writable(&scratch.path.join("none.exe")));
        let mut child = std::process::Command::new(&program)
            .args(["/d", "/k"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("the copy runs");
        let while_it_runs = writable(&program);
        drop(child.stdin.take());
        child.wait().expect("ended");
        assert!(!while_it_runs);
    }
}
