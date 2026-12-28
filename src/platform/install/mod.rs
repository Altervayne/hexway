//! What installing and uninstalling Hexway asks of Windows: the known
//! folders it lives in and those an install folder is weighed against, the
//! Installed apps entry and what the list says about other programs, the
//! Start menu and desktop shortcuts, a folder only this account can reach,
//! the Recycle Bin for the data folders, the lock that keeps one installer at
//! a time, and the facts Setup checks first: elevation, free space and the
//! version a program on disk carries; and starting and waiting on programs.

// Submodules.
mod apps_entry;
mod apps_entry_snapshot;
mod apps_locations;
mod elevation;
mod free_space;
mod known_folders;
mod private_folder;
mod process_end;
mod program_version;
mod recycle_bin;
mod running_programs;
mod setup_lock;
mod shortcut;
mod start_from_shell;
#[cfg(test)]
mod start_from_job_tests;
mod start_program;
mod start_seen;

pub use start_seen::{StartSeen, see_start};
pub use apps_entry::{APPS_ENTRY_KEY, remove_apps_entry, write_apps_entry};
pub use apps_entry_snapshot::{AppsEntrySnapshot, restore_apps_entry, snapshot_apps_entry};
pub use apps_locations::{apps_entry_location, apps_entry_uninstall_command, installed_program_locations};
pub use elevation::runs_elevated;
pub use free_space::free_space;
pub use known_folders::{
    KnownPlace, data_folders, data_folders_of, default_install_folder, desktop_folder, known_place,
    start_menu_programs_folder,
};
pub(in crate::platform) use known_folders::known_folder_with;
pub use private_folder::{create_private_folder, is_private_folder};
pub use process_end::wait_for_process_end;
pub use program_version::{ProgramStrings, program_strings, program_version};
pub use recycle_bin::{Recycling, recycle_file, recycle_folder};
pub use running_programs::{ProgramProcess, processes_named};
pub use setup_lock::SetupLock;
pub use shortcut::{ShortcutFailed, shortcut_target, write_program_shortcut};
#[cfg(test)]
pub use shortcut::write_shortcut;
pub use start_program::{StartRefused, start_program, start_program_with};
