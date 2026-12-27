//! The words of Get started and of the setup rows About gains: the welcome,
//! Start's first tiles, Screens, Start with Windows, the way back out, and
//! showing Get started again.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_help, page_label};
use crate::locale::{PluralKey, TemplateKey, TextKey};

pub const PAGE_GET_STARTED: TextKey = TextKey::new("settings.page.get_started");
const GROUP_WELCOME: TextKey = TextKey::new("settings.group.welcome");
const GROUP_FIRST_TILES: TextKey = TextKey::new("settings.group.first_tiles");
pub(super) const GROUP_YOUR_SCREENS: TextKey = TextKey::new("settings.group.your_screens");
const GROUP_SIGN_IN: TextKey = TextKey::new("settings.group.sign_in");
const GROUP_WAY_BACK: TextKey = TextKey::new("settings.group.way_back");

pub const WELCOME: RowCopy = copy(
    GROUP_WELCOME,
    TextKey::new("settings.row.welcome.label"),
    TextKey::new("settings.row.welcome.help"),
    TextKey::new("settings.row.welcome.keywords"),
);
pub const START_EMPTY: RowCopy = copy(
    GROUP_FIRST_TILES,
    TextKey::new("settings.row.start_empty.label"),
    TextKey::new("settings.row.start_empty.help"),
    TextKey::new("settings.row.start_empty.keywords"),
);
pub const START_EMPTY_BUTTON: TextKey = TextKey::new("settings.button.start_empty");
pub const STEP_UPDATES_FROM_SETUP: TextKey = TextKey::new("settings.step.updates_from_setup");
pub const STEP_START_EMPTY: TextKey = TextKey::new("settings.step.start_empty");
pub const OPEN_SCREENS: RowCopy = page_label(
    GROUP_YOUR_SCREENS,
    TextKey::new("settings.row.open_screens.help"),
    TextKey::new("settings.row.open_screens.keywords"),
);
pub const START_WITH_WINDOWS: RowCopy = copy(
    GROUP_SIGN_IN,
    TextKey::new("settings.row.start_with_windows.label"),
    TextKey::new("settings.row.start_with_windows.help"),
    TextKey::new("settings.row.start_with_windows.keywords"),
);
/// Under the switch when the registry cannot be read.
pub const START_WITH_WINDOWS_UNKNOWN: TextKey =
    TextKey::new("settings.row.start_with_windows.unknown");
/// Under the switch when another copy of Hexway starts at sign-in too.
pub const START_WITH_WINDOWS_OTHER: TextKey = TextKey::new("settings.row.start_with_windows.other");
/// On the status line when the switch could not change.
pub const START_WITH_WINDOWS_NOT_CHANGED: TextKey = TextKey::new("settings.row.start_with_windows.not_changed");
pub const WAY_BACK: RowCopy = page_help(
    GROUP_WAY_BACK,
    TextKey::new("settings.row.way_back.label"),
    TextKey::new("settings.row.way_back.keywords"),
);
pub const FINISH_GET_STARTED: RowCopy = page_help(
    GROUP_WAY_BACK,
    TextKey::new("settings.row.finish_get_started.label"),
    TextKey::new("settings.row.finish_get_started.keywords"),
);
pub const FINISH_BUTTON: TextKey = TextKey::new("settings.button.finish_get_started");
pub const SHOW_GET_STARTED: RowCopy = copy(
    GROUP_WAY_BACK,
    TextKey::new("settings.row.show_get_started.label"),
    TextKey::new("settings.row.show_get_started.help"),
    TextKey::new("settings.row.show_get_started.keywords"),
);
pub const SHOW_GET_STARTED_BUTTON: TextKey = TextKey::new("settings.button.show_get_started");

pub const HANDOVER: RowCopy = copy(
    GROUP_HANDOVER,
    TextKey::new("settings.row.handover.label"),
    TextKey::new("settings.row.handover.help"),
    TextKey::new("settings.row.handover.keywords"),
);
const GROUP_HANDOVER: TextKey = TextKey::new("settings.group.handover");
pub const HANDOVER_BUTTON: TextKey = TextKey::new("settings.button.handover");
/// What `config.ini` holds, said on the handover row.
pub const HANDOVER_HOLDS: TemplateKey<2> =
    TemplateKey::new("settings.handover.holds", ["settings", "launchers"]);
pub const HANDOVER_SETTINGS: PluralKey<0> = PluralKey::new("settings.handover.settings", []);
pub const HANDOVER_LAUNCHERS: PluralKey<0> = PluralKey::new("settings.handover.launchers", []);
pub const HANDOVER_QUESTION: TextKey = TextKey::new("settings.confirm.handover");
pub const HANDOVER_VERB: TextKey = TextKey::new("settings.confirm.handover_verb");
pub const HANDOVER_SCREENS: TextKey = TextKey::new("settings.handover.screens");
pub const HANDOVER_NOT_SAME: TextKey = TextKey::new("settings.handover.not_same");
/// The handover done. Its file: the name `config.ini` took.
pub const HANDOVER_DONE: TemplateKey<1> = TemplateKey::new("settings.handover.done", ["file"]);
pub const HANDOVER_NOT_RENAMED: TextKey = TextKey::new("settings.handover.not_renamed");
pub const HANDOVER_BACK_TAKEN: TextKey = TextKey::new("settings.handover.back_taken");
pub const HANDOVER_BACK_FAILED: TextKey = TextKey::new("settings.handover.back_failed");
pub const STEP_HANDOVER: TextKey = TextKey::new("settings.step.handover");
pub const HANDOVER_STAYS: PluralKey<0> = PluralKey::new("settings.handover.stays", []);
pub const HANDOVER_UNDO_WAITS: TextKey = TextKey::new("settings.handover.undo_waits");
pub const HANDOVER_BACK_ONLY: TextKey = TextKey::new("settings.handover.back_only");
/// The handover done when only the rename was left. Its file: the name
/// `config.ini` took.
pub const HANDOVER_RENAMED_ONLY: TemplateKey<1> =
    TemplateKey::new("settings.handover.renamed_only", ["file"]);
