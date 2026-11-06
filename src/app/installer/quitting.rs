//! Setup asking the running programs of the install to quit, Hexway's and
//! every module's, or ending them on the person's choice, and waiting for
//! them to go. They are found afresh on each go, so one started since the
//! first page is asked too, and where each Hexway runs from is kept so a
//! run that stops can open it again; a module's program only ends.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::steps::{QuitAnswer, Running};
use super::work::WorkLink;
use crate::platform::{running_hexways, wait_for_exit};

/// How long the running Hexways get to quit, together, and how often the
/// wait looks again.
const QUIT_LIMIT: Duration = Duration::from_secs(15);
const QUIT_SLICE: Duration = Duration::from_millis(250);

/// Ask every running Hexway to quit, or end each when `end`, and wait; the
/// program each runs from joins `programs` once.
pub(super) fn quit_running(link: &WorkLink, end: bool, programs: &mut Vec<PathBuf>) -> QuitAnswer {
    if link.stopped() {
        return QuitAnswer::Cancelled;
    }
    let running = running_hexways();
    for program in running.iter().filter(|hexway| hexway.is_hexway()).filter_map(|hexway| hexway.program()) {
        if !programs.iter().any(|known| known.as_os_str().eq_ignore_ascii_case(program.as_os_str())) {
            programs.push(program);
        }
    }
    if !running.iter().all(|hexway| hexway.watchable()) {
        return QuitAnswer::StillRunning;
    }
    for hexway in &running {
        if end {
            hexway.end();
        } else {
            hexway.ask_to_quit();
        }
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
    sorted(running.iter().map(|program| program.is_hexway()))
}

/// What runs, from whether each running program is Hexway: a Hexway
/// before anything, modules' programs alone, or nothing.
fn sorted(hexways: impl IntoIterator<Item = bool>) -> Running {
    hexways.into_iter().fold(Running::Nothing, |found, hexway| match (found, hexway) {
        (_, true) | (Running::Hexway, _) => Running::Hexway,
        _ => Running::Modules,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::sorted;
    use crate::app::installer::steps::Running;

    #[test]
    fn a_hexway_counts_before_any_module_and_modules_alone_only_quit() {
        assert_eq!(sorted([]), Running::Nothing);
        assert_eq!(sorted([false]), Running::Modules, "a lone module's program");
        assert_eq!(sorted([false, true]), Running::Hexway);
        assert_eq!(sorted([true, false]), Running::Hexway, "a module after it never hides a Hexway");
    }
}
