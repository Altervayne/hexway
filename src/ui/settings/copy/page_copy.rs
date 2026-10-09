//! The words of the Start, Hives, Keyboard, Setup and About pages' rows, and
//! of their buttons and choices.

// -- Crate Imports --
use super::row_copy::{GROUP_DEFAULTS, GROUP_HOTKEY, GROUP_RESET, RowCopy, copy};

const GROUP_START: &str = "Start";
const GROUP_BEHAVIOUR: &str = "Behaviour";
const GROUP_BAND: &str = "The band";
const GROUP_HIVES: &str = "Hives";
const GROUP_HEXWAY_HOTKEYS: &str = "Hexway hotkeys";
const GROUP_FILES: &str = "Files";
const GROUP_FOLDERS: &str = "Folders";
const GROUP_WINDOWS_TASKBAR: &str = "The Windows taskbar";
const GROUP_QUIT: &str = "Quit";

const START_HOTKEY_HELP: &str = "Toggles Start on the screen of the window in front.";
const PUT_BACK_HELP: &str = "Returns the windows the last hive switch moved.";

pub const OPEN_START: RowCopy = copy(
    GROUP_START,
    "Open Start",
    "Start opens over this window.",
    "open start show menu",
);
pub const OPEN_START_BUTTON: &str = "Open Start";

pub const EDIT_LAYOUT: RowCopy = copy(
    GROUP_START,
    "Edit the layout",
    "Tiles, pages and folders are arranged in Start itself.",
    "edit start layout tiles pages folders arrange",
);
pub const EDIT_LAYOUT_BUTTON: &str = "Edit layout";

pub const LOCK_LAYOUT: RowCopy = copy(
    GROUP_BEHAVIOUR,
    "Lock Start layout",
    "Drags outside edit mode do nothing.",
    "lock layout drag tiles",
);
pub const BAND: RowCopy = copy(
    GROUP_BAND,
    "The band",
    "The chips under Start's search row, in order.",
    "band chips quick commands actions lock snip show desktop",
);
pub const START_HOTKEY: RowCopy = copy(
    GROUP_HOTKEY,
    "Open Start",
    START_HOTKEY_HELP,
    "hotkey shortcut keyboard keys start ctrl shift space",
);
pub const RESET_START: RowCopy = copy(
    GROUP_RESET,
    "Reset Start to defaults",
    "Your tiles, pages and folders stay. Settings set by config.ini stay too.",
    "reset start defaults",
);

pub const HIVE_MODE: RowCopy = copy(
    GROUP_DEFAULTS,
    "When a hive comes forward",
    "What happens to the other windows on its screens.",
    "hive mode minimize keep open other windows only this on top",
);
pub const HIVE_MODE_CHOICES: &[&str] = &["Minimize everything else", "Keep everything else open"];

pub const OUTLINES: RowCopy = copy(
    GROUP_DEFAULTS,
    "Show where windows land",
    "Outlines on the screen while a hive's windows move.",
    "hive outlines placement where windows land",
);
pub const MEMBER_TABS: RowCopy = copy(
    GROUP_DEFAULTS,
    "Show hive colour on member windows",
    "Their buttons wear the hive's tab.",
    "hive colour color tab member windows",
);
pub const PUT_BACK_HOTKEY: RowCopy = copy(
    GROUP_HOTKEY,
    "Put windows back",
    PUT_BACK_HELP,
    "hotkey shortcut keyboard put back windows undo hive",
);
pub const RESET_HIVES: RowCopy = copy(
    GROUP_RESET,
    "Reset Hives to defaults",
    "Your hives stay. Settings set by config.ini stay too.",
    "reset hives defaults",
);

pub const KEYBOARD_START_HOTKEY: RowCopy = copy(
    GROUP_HEXWAY_HOTKEYS,
    "Open Start",
    START_HOTKEY_HELP,
    "hotkey shortcut keyboard keys start",
);
pub const KEYBOARD_PUT_BACK_HOTKEY: RowCopy = copy(
    GROUP_HEXWAY_HOTKEYS,
    "Put windows back",
    PUT_BACK_HELP,
    "hotkey shortcut keyboard put back windows",
);
/// A hive's hotkey row; its label is the hive's own name.
pub const HIVE_HOTKEY: RowCopy = copy(
    GROUP_HIVES,
    "",
    "Brings the hive forward; pressed again on the active hive, puts its windows back.",
    "hotkey shortcut keyboard hive bring forward",
);

pub const CONFIG_FILE: RowCopy = copy(
    GROUP_FILES,
    "config.ini",
    "Your own file. Hexway reads it and never writes it; what it sets wins and shows a lock.",
    "config.ini ini file hand edit locked open",
);
pub const CONFIG_FILE_BUTTON: &str = "Open config.ini";

pub const LOCKS: RowCopy = copy(
    GROUP_FILES,
    "Set by config.ini",
    "Every setting config.ini sets, with the line that sets it.",
    "locked config.ini overrides set by",
);
pub const BACKUPS: RowCopy = copy(
    GROUP_FILES,
    "Backups",
    "Hexway keeps a save point before each save it makes, in its backups folder.",
    "backups restore yesterday undo older save points",
);
pub const BACKUPS_BUTTON: &str = "Open the folder";

pub const RESET_ALL: RowCopy = copy(
    GROUP_RESET,
    "Reset all Hexway settings",
    "A backup is taken first. Start's layout, hives and pins stay. Settings set by config.ini stay too.",
    "reset everything defaults factory all",
);
/// The button that opens a reset's confirm.
pub const RESET_BUTTON: &str = "Reset...";

pub const FOLDERS: RowCopy = copy(
    GROUP_FOLDERS,
    "Folders Hexway uses",
    "",
    "folders appdata localappdata settings files backups paths",
);
pub const WINDOWS_TASKBAR: RowCopy = copy(
    GROUP_WINDOWS_TASKBAR,
    "The Windows taskbar",
    "Hexway runs beside it and changes nothing in Windows.",
    "windows taskbar settings beside auto-hide",
);
pub const WINDOWS_TASKBAR_BUTTON: &str = "Open Windows taskbar settings";

pub const QUIT: RowCopy = copy(
    GROUP_QUIT,
    "Quit Hexway",
    "Its bars close, and Start no longer opens until you start Hexway again from the Windows Start menu.",
    "quit exit close hexway stop",
);
pub const QUIT_BUTTON: &str = "Quit Hexway";
