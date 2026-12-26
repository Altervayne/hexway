//! The info sheets: the detail a row's or a group's info button opens under
//! it, a title then its lines. A line is either keycaps and what they do, or
//! one short statement. The order of the lines lives here, so a catalog can
//! neither reorder nor drop one; a keycap is a key's name from `[key]`, or a
//! cap that is not a word. A group's sheet is keyed by its heading, so a
//! group shown on two pages opens the same sheet on both.

// -- Crate Imports --
use super::page_copy::GROUP_WINDOWS_KEY;
use crate::locale::TextKey;
use crate::ui::copy::{KEY_ALT, KEY_CTRL, KEY_ESCAPE, KEY_SHIFT, KEY_WIN};

/// What an info button opens.
#[derive(Debug, PartialEq, Eq)]
pub struct Sheet {
    pub title: TextKey,
    pub lines: &'static [SheetLine],
}

/// One line of a sheet.
#[derive(Debug, PartialEq, Eq)]
pub enum SheetLine {
    /// Keycaps, then what they do.
    Keys(&'static [KeyPart], TextKey),
    /// One short statement.
    Text(TextKey),
}

/// One keycap of a sheet's chord.
#[derive(Debug, PartialEq, Eq)]
pub enum KeyPart {
    /// A key's name from `[key]`: Win, Ctrl, Maj in French.
    Name(TextKey),
    /// A cap that is not a word: "1-9", "T", "B".
    Cap(&'static str),
}

const WIN: KeyPart = KeyPart::Name(KEY_WIN);
const CTRL: KeyPart = KeyPart::Name(KEY_CTRL);
const DIGITS: KeyPart = KeyPart::Cap("1-9");

/// The Windows key's chords Hexway's bar takes.
pub const SHORTCUTS_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.shortcuts.title"),
    lines: &[
        SheetLine::Keys(&[WIN, DIGITS], TextKey::new("settings.sheet.shortcuts.open")),
        SheetLine::Keys(&[WIN, KeyPart::Name(KEY_SHIFT), DIGITS], TextKey::new("settings.sheet.shortcuts.new_window")),
        SheetLine::Keys(&[WIN, CTRL, DIGITS], TextKey::new("settings.sheet.shortcuts.cycle")),
        SheetLine::Keys(&[WIN, KeyPart::Name(KEY_ALT), DIGITS], TextKey::new("settings.sheet.shortcuts.menu")),
        SheetLine::Keys(&[WIN, KeyPart::Cap("T")], TextKey::new("settings.sheet.shortcuts.windows")),
        SheetLine::Keys(&[WIN, KeyPart::Cap("B")], TextKey::new("settings.sheet.shortcuts.tray")),
        SheetLine::Keys(&[CTRL, KeyPart::Name(KEY_ESCAPE)], TextKey::new("settings.sheet.shortcuts.windows_start")),
        SheetLine::Text(TextKey::new("settings.sheet.shortcuts.watched")),
    ],
};

/// What replacing the Windows taskbar changes.
pub const CHANGES_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.changes.title"),
    lines: &[
        SheetLine::Text(TextKey::new("taskbar.change_hidden")),
        SheetLine::Text(TextKey::new("taskbar.change_tray")),
        SheetLine::Text(TextKey::new("taskbar.change_start")),
        SheetLine::Text(TextKey::new("taskbar.change_auto_hide")),
        SheetLine::Text(TextKey::new("taskbar.change_own_auto_hide")),
        SheetLine::Text(TextKey::new("taskbar.change_missing")),
        SheetLine::Text(TextKey::new("taskbar.change_eject")),
    ],
};

/// Every way the Windows taskbar comes back.
pub const WAY_BACK_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.way_back.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.way_back.turn_off")),
        SheetLine::Text(TextKey::new("settings.sheet.way_back.ended")),
        SheetLine::Text(TextKey::new("settings.sheet.way_back.until_then")),
    ],
};

/// What the Windows key's hook sees, and what it cannot.
pub const WATCHES_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.watches.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.watches.only")),
        SheetLine::Text(TextKey::new("settings.sheet.watches.warned")),
        SheetLine::Keys(&[CTRL, KeyPart::Name(KEY_ESCAPE)], TextKey::new("settings.sheet.watches.windows_start")),
        SheetLine::Text(TextKey::new("settings.sheet.watches.administrator")),
        SheetLine::Text(TextKey::new("settings.sheet.watches.fullscreen")),
        SheetLine::Text(TextKey::new("settings.sheet.watches.never_asks")),
    ],
};

/// Why Bluetooth comes back on, and when it cannot.
pub const BLUETOOTH_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.bluetooth.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.bluetooth.back_on")),
        SheetLine::Text(TextKey::new("settings.sheet.bluetooth.quitting")),
        SheetLine::Text(TextKey::new("settings.sheet.bluetooth.ending")),
    ],
};

/// How a popped-out bar hides and comes back.
pub const POP_OUT_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.pop_out.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.pop_out.hides")),
        SheetLine::Text(TextKey::new("settings.sheet.pop_out.delays")),
    ],
};

/// Which apps show their menus in the top bar, and which cannot.
pub const APP_MENUS_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.app_menus.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.app_menus.classic")),
        SheetLine::Text(TextKey::new("settings.sheet.app_menus.none")),
        SheetLine::Text(TextKey::new("settings.sheet.app_menus.elevated")),
        SheetLine::Text(TextKey::new("settings.sheet.app_menus.name")),
    ],
};

/// The sheets a group's heading opens, by the heading's key.
pub const GROUP_SHEETS: &[(TextKey, &Sheet)] = &[(GROUP_WINDOWS_KEY, &WATCHES_SHEET)];

/// The sheet the group headed `group` opens, if any.
pub fn group_sheet(group: TextKey) -> Option<&'static Sheet> {
    GROUP_SHEETS
        .iter()
        .find(|(heading, _)| *heading == group)
        .map(|(_, sheet)| *sheet)
}
