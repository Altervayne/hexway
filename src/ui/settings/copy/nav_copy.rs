//! The words of finding one's way in the settings window: what a search
//! result says of a row revealed in place, the reasons a row or a group
//! waits, and the group headings the pages gained.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

/// A revealed row's result: `{setting}` is the row that reveals it,
/// `{value}` the choice that does.
pub const SHOWS_WHEN: TemplateKey<2> = TemplateKey::new("settings.search.shows_when", ["setting", "value"]);
/// A subpage's place: `{parent}` is the page it sits under, `{page}` its own
/// name.
pub const CRUMBS: TemplateKey<2> = TemplateKey::new("settings.search.crumbs", ["parent", "page"]);
/// The takeover flow's rows, which the switch reveals.
pub const SHOWS_WHILE_REPLACING: TextKey = TextKey::new("settings.search.shows_while_replacing");
/// The flow's rows once Hexway replaces the Windows taskbar, and the trial's
/// answers outside the trial.
pub const SHOWS_BEFORE_REPLACING: TextKey = TextKey::new("settings.search.shows_before_replacing");
pub const SHOWS_DURING_TRIAL: TextKey = TextKey::new("settings.search.shows_during_trial");
/// The status line after a revealed row's result opened its revealer.
pub const REVEALED_STATUS: TemplateKey<2> =
    TemplateKey::new("settings.search.revealed_status", ["label", "condition"]);

/// The trial's seconds left, beside Keep while something else is said.
pub const SECONDS: TemplateKey<1> = TemplateKey::new("common.seconds", ["value"]);

// Why a row or a group waits.
pub const WORKS_WHILE_REPLACING: TextKey = TextKey::new("settings.reason.works_while_replacing");
pub const WORKS_WITH_WIN_SHORTCUTS: TextKey = TextKey::new("settings.reason.works_with_win_shortcuts");
pub const KEYS_NOT_KEPT: TextKey = TextKey::new("settings.reason.keys_not_kept");
pub const NOTHING_TO_MOVE: TextKey = TextKey::new("settings.reason.nothing_to_move");
pub const TRAY_BESIDE: TextKey = TextKey::new("settings.reason.tray_beside");
pub const HIVE_HOTKEYS_EMPTY: TextKey = TextKey::new("settings.reason.hive_hotkeys_empty");
#[expect(dead_code, reason = "nothing shows Hexsnap's Print Screen switch yet")]
pub const PRINT_SCREEN_WINDOWS: TextKey = TextKey::new("settings.reason.print_screen_windows");

// The headings of the cards the pages gained.
pub const GROUP_READY: TextKey = TextKey::new("settings.group.ready");
pub const GROUP_BAR_END: TextKey = TextKey::new("settings.group.bar_end");

/// The Keyboard page's hive shortcuts while there is no hive.
pub const HIVE_HOTKEYS: RowCopy = copy(
    TextKey::new("settings.group.hives"),
    TextKey::new("settings.row.hive_hotkeys.label"),
    HIVE_HOTKEYS_EMPTY,
    TextKey::new("settings.row.hive_hotkeys.keywords"),
);
