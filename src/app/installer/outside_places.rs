//! Where a run writes outside the install folder: the Installed apps entry's
//! key, the Start menu's and the desktop's folders, and the temp folder that
//! holds Setup's report and the copies uninstallers leave. Found once when
//! the run begins; a test points each at a scratch place of its own.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::platform::{APPS_ENTRY_KEY, desktop_folder, start_menu_programs_folder};

/// The name of the copy an uninstaller leaves in `%TEMP%`, before its id.
const UNINSTALL_LEFTOVER: &str = "hexway-uninstall-";

/// The places a run writes outside the install folder.
#[derive(Clone, Debug)]
pub(super) struct OutsidePlaces {
    /// Under the current user's registry hive.
    pub(super) apps_entry_key: String,
    /// The Start menu's Programs folder and the desktop, when Windows names
    /// them.
    pub(super) links: [Option<PathBuf>; 2],
    pub(super) temp: PathBuf,
}

impl OutsidePlaces {
    /// The places on this PC.
    pub(super) fn this_pc() -> OutsidePlaces {
        OutsidePlaces {
            apps_entry_key: APPS_ENTRY_KEY.to_owned(),
            links: [start_menu_programs_folder(), desktop_folder()],
            temp: std::env::temp_dir(),
        }
    }

    /// Remove the copies uninstallers left in the temp folder, best effort:
    /// one that still runs stays.
    pub(super) fn sweep_uninstall_leftovers(&self) {
        let Ok(entries) = std::fs::read_dir(&self.temp) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with(UNINSTALL_LEFTOVER) && name.ends_with(".exe") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
