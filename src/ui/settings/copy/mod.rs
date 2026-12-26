//! Every word the settings window shows, as named text apart from the code
//! that lays it out and acts on it: each row's words and the words search
//! finds it by, the window's own words, its sentences and templates, and the
//! hotkey refusals. The application words the steps and lines it makes from
//! here too.

// Submodules.
mod account_layout_copy;
mod alignment_copy;
mod calendar_copy;
mod chrome;
mod connection_copy;
mod quiet_copy;
mod colours_copy;
mod dock_room_copy;
mod glass_copy;
mod editor_copy;
mod hive_editor_copy;
mod history_hotkey_copy;
mod ring_copy;
mod ring_hotkey_copy;
mod history_settings_copy;
mod hotkey_copy;
mod installation_copy;
mod look_copy;
mod messages;
mod nav_copy;
mod page_copy;
mod pictures_copy;
mod reasons;
mod record_copy;
mod row_copy;
mod scope_copy;
mod screen_copy;
mod screen_tools_copy;
mod setup_copy;
mod setup_file_copy;
mod sheet_copy;
mod shortcut_copy;
mod side_copy;
mod snap_copy;
mod sound_copy;
mod start_button_copy;
mod taskbar_copy;
mod terminal_copy;
mod tray_copy;
mod visibility_copy;

pub use crate::ui::copy::{KEY_ALT, KEY_CTRL, KEY_SHIFT, KEY_SPACE, KEY_WIN};
pub use account_layout_copy::*;
pub use alignment_copy::*;
pub use calendar_copy::*;
pub use chrome::*;
pub use connection_copy::*;
pub use quiet_copy::*;
pub use colours_copy::*;
pub use dock_room_copy::*;
pub use glass_copy::*;
pub use editor_copy::*;
pub use hive_editor_copy::*;
pub use history_hotkey_copy::*;
pub use ring_copy::*;
pub use ring_hotkey_copy::*;
pub use history_settings_copy::*;
pub use hotkey_copy::*;
pub use installation_copy::*;
pub use look_copy::*;
pub use messages::*;
pub use nav_copy::*;
pub use page_copy::*;
pub use pictures_copy::*;
pub use reasons::{edit_refusal_reason, save_refusal_reason};
pub use record_copy::*;
pub use row_copy::RowCopy;
pub use scope_copy::*;
pub use screen_copy::*;
pub use screen_tools_copy::*;
pub use setup_copy::*;
pub use setup_file_copy::*;
pub use sheet_copy::*;
pub use shortcut_copy::*;
pub use side_copy::*;
pub use snap_copy::*;
pub use sound_copy::*;
pub use start_button_copy::*;
pub use taskbar_copy::*;
pub use terminal_copy::*;
pub use tray_copy::*;
pub use visibility_copy::*;
