//! `hexway.exe --restore-shell`: the one way Hexway runs without a window. It
//! puts the Windows taskbar back from the record, as the documented fix,
//! through the same settling a start uses; the uninstaller settles the
//! record the same way, in its own process. A Hexway that still runs and
//! holds the taskbar is left to give it back itself.

// -- Crate Imports --
use super::process_hands::ProcessHands;
use super::recovery::{Settled, settle};
use super::way_back::WayBack;
use crate::config::{RestoreFile, default_restore_path, installation_of};
use crate::platform::{machine_guid, process_runs};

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

/// Put the Windows taskbar back from a record nobody gave back. `None`
/// without a `%LOCALAPPDATA%`, so no record to read.
pub(in crate::app) fn settle_record() -> Option<Settled> {
    let mut hands = process_hands()?;
    let read = hands.read_record();
    Some(settle(&mut hands, &read, WayBack::RestoreCommand.last_end(), process_runs))
}

/// `--restore-shell`: put the Windows taskbar back from a record nobody gave
/// back, and say what was done.
pub fn restore_shell() {
    let Some(settled) = settle_record() else {
        eprintln!("hexway: %LOCALAPPDATA% is unset; there is no note about Windows' taskbar to read");
        return;
    };
    match settled {
        Settled::Nothing => eprintln!("hexway: Hexway had not changed Windows' taskbar"),
        Settled::HolderRuns => eprintln!("hexway: Hexway is running and holds Windows' taskbar: quit it to bring it back"),
        Settled::Restored { checked: true } => eprintln!("hexway: Windows' taskbar is back as it was"),
        Settled::Restored { checked: false } => eprintln!("hexway: Windows' taskbar is back, but its auto-hide was not put back"),
        Settled::ShownOnly => eprintln!("hexway: Windows' taskbar is shown; its auto-hide is left as it is"),
        Settled::Foreign => eprintln!("hexway: the note about Windows' taskbar came from another PC and was set aside"),
    }
}
