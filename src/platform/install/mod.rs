//! What installing and uninstalling Hexway asks of Windows: the known
//! folders it lives in, the Installed apps entry, the Recycle Bin for the
//! data folders, and the lock that keeps one installer at a time.

// Submodules.
mod apps_entry;
mod known_folders;
mod recycle_bin;
mod setup_lock;

pub use apps_entry::{APPS_ENTRY_KEY, remove_apps_entry, write_apps_entry};
pub use known_folders::{data_folders, install_folder, start_menu_programs_folder};
pub use recycle_bin::{Recycling, recycle_folder};
pub use setup_lock::SetupLock;
