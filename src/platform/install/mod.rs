//! What installing and uninstalling Hexway asks of Windows: the known
//! folders it lives in, the Installed apps entry, the Start menu shortcut,
//! the Recycle Bin for the data folders, the lock that keeps one installer at
//! a time, and the facts Setup checks first: elevation, free space and the
//! version a program on disk carries; and starting the installed Hexway.

// Submodules.
mod apps_entry;
mod apps_entry_snapshot;
mod elevation;
mod free_space;
mod known_folders;
mod program_version;
mod recycle_bin;
mod setup_lock;
mod shortcut;
mod start_program;

pub use apps_entry::{APPS_ENTRY_KEY, remove_apps_entry, write_apps_entry};
pub use apps_entry_snapshot::{AppsEntrySnapshot, restore_apps_entry, snapshot_apps_entry};
pub use elevation::runs_elevated;
pub use free_space::free_space;
pub use known_folders::{data_folders, install_folder, start_menu_programs_folder};
pub use program_version::program_version;
pub use recycle_bin::{Recycling, recycle_folder};
pub use setup_lock::SetupLock;
pub use shortcut::write_shortcut;
pub use start_program::{StartRefused, start_program};
