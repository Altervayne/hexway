//! `hexway.exe --restore-shell`: the one way Hexway runs without a window. It
//! puts the Windows taskbar back from the record, for the uninstaller and as
//! the documented fix, through the same settling a start uses. A Hexway that
//! still runs and holds the taskbar is left to give it back itself. Any
//! other argument starts Hexway as usual.

// -- Std Imports --
use std::ffi::OsString;

// -- Crate Imports --
use super::process_hands::ProcessHands;
use super::recovery::{Settled, settle};
use super::way_back::WayBack;
use crate::config::{RestoreFile, default_restore_path, installation_of};
use crate::platform::{machine_guid, process_runs};

/// The argument that puts the Windows taskbar back and ends.
const RESTORE_SHELL: &str = "--restore-shell";

/// How this launch runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Normal,
    RestoreShell,
}

/// How `arguments` (the program's own first) ask this launch to run.
pub fn launch_mode(arguments: impl IntoIterator<Item = OsString>) -> LaunchMode {
    let words: Vec<String> = arguments.into_iter().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    match words.as_slice() {
        [word] if word.eq_ignore_ascii_case(RESTORE_SHELL) => LaunchMode::RestoreShell,
        _ => LaunchMode::Normal,
    }
}

/// This installation, as the record and `state.ini` name it, when its
/// `MachineGuid` reads.
pub(in crate::app) fn this_installation() -> Option<String> {
    machine_guid().map(|guid| installation_of(&guid))
}

/// The hands of this process over the record, or `None` without a
/// `%LOCALAPPDATA%` to keep it in.
pub(in crate::app) fn process_hands() -> Option<ProcessHands> {
    let path = default_restore_path()?;
    Some(ProcessHands::new(RestoreFile::new(path), this_installation().unwrap_or_default()))
}

/// `--restore-shell`: put the Windows taskbar back from a record nobody gave
/// back, and say what was done.
pub fn restore_shell() {
    let Some(mut hands) = process_hands() else {
        eprintln!("hexway: %LOCALAPPDATA% is unset; there is no note about Windows' taskbar to read");
        return;
    };
    let read = hands.read_record();
    match settle(&mut hands, &read, WayBack::RestoreCommand.last_end(), process_runs) {
        Settled::Nothing => eprintln!("hexway: Hexway had not changed Windows' taskbar"),
        Settled::HolderRuns => eprintln!("hexway: Hexway is running and holds Windows' taskbar: quit it to bring it back"),
        Settled::Restored { checked: true } => eprintln!("hexway: Windows' taskbar is back as it was"),
        Settled::Restored { checked: false } => eprintln!("hexway: Windows' taskbar is back, but its auto-hide was not put back"),
        Settled::ShownOnly => eprintln!("hexway: Windows' taskbar is shown; its auto-hide is left as it is"),
        Settled::Foreign => eprintln!("hexway: the note about Windows' taskbar came from another PC and was set aside"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LaunchMode, launch_mode};
    use std::ffi::OsString;

    fn mode(words: &[&str]) -> LaunchMode {
        launch_mode(words.iter().map(OsString::from))
    }

    #[test]
    fn only_the_restore_argument_alone_runs_the_restore() {
        assert_eq!(mode(&["hexway.exe", "--restore-shell"]), LaunchMode::RestoreShell);
        assert_eq!(mode(&["hexway.exe", "--RESTORE-SHELL"]), LaunchMode::RestoreShell);
        assert_eq!(mode(&["hexway.exe"]), LaunchMode::Normal);
        assert_eq!(mode(&["hexway.exe", "--restore-shell", "now"]), LaunchMode::Normal);
        assert_eq!(mode(&["--restore-shell"]), LaunchMode::Normal, "the program's own name is never an argument");
    }
}
