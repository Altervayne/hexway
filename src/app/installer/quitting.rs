//! Setup asking the running programs of the install to quit, Hexway's and
//! every module's, or ending them on the person's choice, and waiting for
//! them to go. They are found afresh on each go, so one started since the
//! first page is asked too, and where each Hexway runs from is kept so a
//! run that stops can open it again; a module's program only ends. A
//! Hexway's guardian is waited for like a module's program but only ever
//! asked: it ends once its Hexway has, putting the taskbar back for one that
//! was ended holding it, and is never opened again.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::steps::{QuitAnswer, Running};
use super::work::WorkLink;
use crate::app::quit_bound::QUIT_LIMIT;
use crate::platform::{RunningHexway, running_hexways, wait_for_exit};

/// How often the wait for the running Hexways to quit looks again.
const QUIT_SLICE: Duration = Duration::from_millis(250);

/// What a running program of the install is, as the quit treats it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    Hexway,
    Module,
    Guardian,
}

fn found_of(program: &RunningHexway) -> Found {
    if program.is_hexway() {
        Found::Hexway
    } else if program.is_guardian() {
        Found::Guardian
    } else {
        Found::Module
    }
}

/// Whether a program found as `found` is opened again after the run.
fn reopens(found: Found) -> bool {
    found == Found::Hexway
}

/// Ask every running Hexway to quit, or end each when `end`, and wait; the
/// program each runs from joins `programs` once.
pub(super) fn quit_running(link: &WorkLink, end: bool, programs: &mut Vec<PathBuf>) -> QuitAnswer {
    if link.stopped() {
        return QuitAnswer::Cancelled;
    }
    let running = running_hexways();
    let reopened = running.iter().filter(|program| reopens(found_of(program)));
    for program in reopened.filter_map(RunningHexway::program) {
        if !programs.iter().any(|known| known.as_os_str().eq_ignore_ascii_case(program.as_os_str())) {
            programs.push(program);
        }
    }
    if !running.iter().all(|hexway| hexway.watchable()) {
        return QuitAnswer::StillRunning;
    }
    for hexway in &running {
        hexway.stop(end);
    }
    let started = Instant::now();
    while started.elapsed() < QUIT_LIMIT {
        if wait_for_exit(&running, QUIT_SLICE) {
            return QuitAnswer::Ended;
        }
    }
    QuitAnswer::StillRunning
}

/// What of the install runs now.
pub(super) fn any_running() -> Running {
    let running = running_hexways();
    sorted(running.iter().map(found_of))
}

/// What runs, from what each running program is: a Hexway before anything,
/// modules' programs or guardians alone, which only quit, or nothing.
fn sorted(found: impl IntoIterator<Item = Found>) -> Running {
    found.into_iter().fold(Running::Nothing, |sorted, found| match (sorted, found) {
        (_, Found::Hexway) | (Running::Hexway, _) => Running::Hexway,
        _ => Running::Modules,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Found, reopens, sorted};
    use crate::app::installer::steps::Running;

    #[test]
    fn a_hexway_counts_before_any_module_and_modules_alone_only_quit() {
        assert_eq!(sorted([]), Running::Nothing);
        assert_eq!(sorted([Found::Module]), Running::Modules, "a lone module's program");
        assert_eq!(sorted([Found::Module, Found::Hexway]), Running::Hexway);
        assert_eq!(sorted([Found::Hexway, Found::Module]), Running::Hexway, "a module after it never hides a Hexway");
    }

    #[test]
    fn a_guardian_is_waited_for_and_never_opened_again() {
        assert_eq!(sorted([Found::Guardian]), Running::Modules, "a guardian left alone is still waited for");
        assert_eq!(sorted([Found::Hexway, Found::Guardian]), Running::Hexway, "its Hexway quits and opens again");
        assert_eq!(sorted([Found::Guardian, Found::Hexway]), Running::Hexway);
        assert!(reopens(Found::Hexway));
        assert!(!reopens(Found::Guardian), "the reopened Hexway starts its own at its next take");
        assert!(!reopens(Found::Module));
    }
}
