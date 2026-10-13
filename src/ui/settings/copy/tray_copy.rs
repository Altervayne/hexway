//! The words of the Tray page, reached from the Bar page: the way there and
//! back, and the icons Hexway holds now, each with the move that puts it on
//! the bar or among the hidden icons; and the Keyboard page's shortcut to
//! the tray's keyboard panel.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

pub const PAGE_TRAY: TextKey = TextKey::new("settings.page.tray");

const GROUP_TRAY: TextKey = TextKey::new("settings.group.tray");
const GROUP_TRAY_BACK: TextKey = TextKey::new("settings.group.tray_back");

pub const TRAY_PAGE: RowCopy = copy(
    GROUP_TRAY,
    TextKey::new("settings.row.tray_page.label"),
    TextKey::new("settings.row.tray_page.help"),
    TextKey::new("settings.row.tray_page.keywords"),
);
pub const TRAY_PAGE_BUTTON: TextKey = TextKey::new("settings.button.tray_page");
pub const TRAY_BACK: RowCopy = copy(
    GROUP_TRAY_BACK,
    TextKey::new("settings.row.tray_back.label"),
    TextKey::new("settings.row.tray_back.help"),
    TextKey::new("settings.row.tray_back.keywords"),
);
pub const TRAY_ICONS: RowCopy = copy(
    GROUP_TRAY,
    TextKey::new("settings.row.tray_icons.label"),
    TextKey::new("settings.row.tray_icons.help"),
    TextKey::new("settings.row.tray_icons.keywords"),
);

pub const TRAY_HOTKEY_STEP: TextKey = TextKey::new("settings.row.tray_hotkey.step");
pub const TRAY_HOTKEY: RowCopy = copy(
    TextKey::new("settings.group.hexway_hotkeys"),
    TextKey::new("settings.row.tray_hotkey.label"),
    TextKey::new("settings.row.tray_hotkey.help"),
    TextKey::new("settings.row.tray_hotkey.keywords"),
)
.with_step(TRAY_HOTKEY_STEP);
