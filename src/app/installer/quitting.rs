//! Setup asking the running programs of the install to quit, Hexway's and
//! every module's, or ending them on the person's choice, and waiting for
//! them to go. They are found afresh on each go, so one started since the
//! first page is asked too, and where each Hexway runs from is kept so a
//! run that stops can open it again; a module's program only ends. A
//! Hexway's guardian is waited for like a module's program but only ever
//! asked: it ends once its Hexway has, putting the taskbar back for one that
//! was ended holding it, and is never opened again. How they are asked, and
//! what is never lost on the way, is `quit_programs`.

// -- Std Imports --
use std::path::PathBuf;
use std::time::Duration;

// -- Crate Imports --
use super::steps::{QuitAnswer, Running};
use super::work::WorkLink;
use crate::app::busy_marks::BusyMarks;
use crate::app::quit_bound::QUIT_LIMIT;
use crate::app::quit_programs::{ProgramsQuit, QUIT_SLICE, quit_programs};
use crate::platform::{RunningHexway, running_hexways};
use crate::ui::Busy;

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
/// program each runs from joins `programs` once. `asked` turns true when one
/// was asked that may still be on its way out.
pub(super) fn quit_running(link: &WorkLink, end: bool, programs: &mut Vec<PathBuf>, asked: &mut bool) -> QuitAnswer {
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
    let came_to = quit_programs(running_hexways, end, std::thread::sleep);
    *asked |= matches!(came_to, ProgramsQuit::StillRunning | ProgramsQuit::Held(_));
    match came_to {
        ProgramsQuit::Ended => QuitAnswer::Ended,
        ProgramsQuit::StillRunning | ProgramsQuit::Unwatched => QuitAnswer::StillRunning,
        ProgramsQuit::Busy(busy) | ProgramsQuit::Held(busy) if holder_hangs() => QuitAnswer::Hung(busy),
        ProgramsQuit::Busy(busy) | ProgramsQuit::Held(busy) => QuitAnswer::Busy(busy),
    }
}

/// Whether a program that holds work answers nothing, so no quit reaches it.
fn holder_hangs() -> bool {
    running_hexways().iter().any(|program| BusyMarks::from_bits(program.busy_marks()).waited_for().is_some() && program.hung())
}

/// Wait for the Hexways asked to quit that hold no work, at most as long as a
/// quit may take.
pub(super) fn wait_for_asked() {
    let leaves = |program: &RunningHexway| {
        program.is_hexway() && BusyMarks::from_bits(program.busy_marks()).waited_for().is_none()
    };
    let mut waited = Duration::ZERO;
    while waited < QUIT_LIMIT && running_hexways().iter().any(leaves) {
        std::thread::sleep(QUIT_SLICE);
        waited += QUIT_SLICE;
    }
}

/// What a running program is busy with that a quit would end without
/// waiting for it.
pub(super) fn busy_now() -> Option<Busy> {
    let marks = running_hexways().iter().map(|program| BusyMarks::from_bits(program.busy_marks())).reduce(BusyMarks::joined);
    marks.and_then(BusyMarks::ended_by_a_quit)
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
