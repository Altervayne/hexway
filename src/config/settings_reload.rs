//! `settings.ini` changed on disk while Hexway runs: the session catches up,
//! and what the reload set aside or dropped is reported on stderr.

// -- Crate Imports --
use super::diagnostic::FilePolicy;
use super::paths::SETTINGS_FILE_NAME;
use super::loaders::print_report;
use super::settings::{DiskChange, EditRefused, SettingsSession};

/// Bring the session up to date with `settings.ini` as it is on disk now,
/// reporting the problems of a file that reloads.
pub fn settings_changed_on_disk(
    session: &mut SettingsSession,
    bytes: Option<Vec<u8>>,
) -> DiskChange {
    let mut diagnostics = Vec::new();
    let change = session.changed_on_disk(bytes, &mut diagnostics);
    if let DiskChange::Unreadable { reason } = &change {
        eprintln!(
            "hexway: settings.ini changed outside Hexway and now {reason}; it cannot be read, \
             so Hexway keeps the settings it read before and does not save over it"
        );
    }
    if let DiskChange::Reloaded {
        committed,
        dropped_edits,
        ..
    } = &change
    {
        let replay = if committed.snapshot.is_some() {
            ", then saved your change on top"
        } else {
            ""
        };
        eprintln!("hexway: settings.ini changed outside Hexway; reloaded it{replay}");
        print_report(SETTINGS_FILE_NAME, FilePolicy::SettingsFile, diagnostics);
        let emptied = dropped_edits
            .iter()
            .filter(|(_, refused)| *refused == EditRefused::FileEmptied)
            .count();
        if emptied > 0 {
            let refused = EditRefused::FileEmptied;
            eprintln!("hexway: {emptied} unsaved change(s) were not kept: {refused}");
        }
        for (operation, refused) in dropped_edits {
            if *refused != EditRefused::FileEmptied {
                let subject = operation.subject();
                eprintln!("hexway: the change to {subject} was not kept: {refused}");
            }
        }
    }
    change
}
