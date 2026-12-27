//! The words of Hexpick's and Hexspan's pages, and what the settings window
//! says when their file cannot be saved. The copy formats are code and read the
//! same in every language; the unit's two names and every other line are
//! words.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_MODULES: TextKey = TextKey::new("settings.page.modules");

pub const GROUP_HEXPICK: TextKey = TextKey::new("settings.group.hexpick");
pub const GROUP_HEXSPAN: TextKey = TextKey::new("settings.group.hexspan");

pub const PICK_HOTKEY_STEP: TextKey = TextKey::new("settings.row.pick_hotkey.step");
pub const PICK_HOTKEY: RowCopy = copy(
    GROUP_HEXPICK,
    TextKey::new("settings.row.pick_hotkey.label"),
    TextKey::new("settings.row.pick_hotkey.help"),
    TextKey::new("settings.row.pick_hotkey.keywords"),
)
.with_step(PICK_HOTKEY_STEP);

pub const COPY_FORMAT: RowCopy = copy(
    GROUP_HEXPICK,
    TextKey::new("settings.row.copy_format.label"),
    TextKey::new("settings.row.copy_format.help"),
    TextKey::new("settings.row.copy_format.keywords"),
)
.with_step(TextKey::new("settings.row.copy_format.step"));
pub const COPY_FORMAT_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.copy_format.hex"),
    TextKey::new("settings.choice.copy_format.rgb"),
    TextKey::new("settings.choice.copy_format.hsl"),
];

pub const MEASURE_HOTKEY_STEP: TextKey = TextKey::new("settings.row.measure_hotkey.step");
pub const MEASURE_HOTKEY: RowCopy = copy(
    GROUP_HEXSPAN,
    TextKey::new("settings.row.measure_hotkey.label"),
    TextKey::new("settings.row.measure_hotkey.help"),
    TextKey::new("settings.row.measure_hotkey.keywords"),
)
.with_step(MEASURE_HOTKEY_STEP);

pub const RULER_UNIT: RowCopy = copy(
    GROUP_HEXSPAN,
    TextKey::new("settings.row.ruler_unit.label"),
    TextKey::new("settings.row.ruler_unit.help"),
    TextKey::new("settings.row.ruler_unit.keywords"),
)
.with_step(TextKey::new("settings.row.ruler_unit.step"));
pub const RULER_UNIT_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.ruler_unit.px"),
    TextKey::new("settings.choice.ruler_unit.dip"),
];

/// The setting as a step names it, for either module's snapping.
pub const SNAP_TO_EDGES_STEP: TextKey = TextKey::new("settings.row.snap_to_edges.step");
pub const SNAP_TO_EDGES: RowCopy = copy(
    GROUP_HEXSPAN,
    TextKey::new("settings.row.snap_to_edges.label"),
    TextKey::new("settings.row.snap_to_edges.help"),
    TextKey::new("settings.row.snap_to_edges.keywords"),
)
.with_step(SNAP_TO_EDGES_STEP);

// The colour history window.
pub const HISTORY_TITLE: TextKey = TextKey::new("hexpick.history.title");
pub const HISTORY_PICK: TextKey = TextKey::new("hexpick.history.pick");
pub const HISTORY_FAVOURITES: TextKey = TextKey::new("hexpick.history.favourites");
pub const HISTORY_HISTORY: TextKey = TextKey::new("hexpick.history.history");
pub const HISTORY_CLEAR_HISTORY: TextKey = TextKey::new("hexpick.history.clear_history");
pub const HISTORY_EMPTY: TextKey = TextKey::new("hexpick.history.empty_list");
pub const HISTORY_CLEAR_ASK: TextKey = TextKey::new("hexpick.history.clear_ask");
pub const HISTORY_CLEAR: TextKey = TextKey::new("hexpick.history.clear");
pub const HISTORY_CANCEL: TextKey = TextKey::new("common.cancel");
pub const HISTORY_SAMPLE: TextKey = TextKey::new("hexpick.history.sample");
pub const HISTORY_READABLE: TextKey = TextKey::new("hexpick.history.readable");
pub const HISTORY_BODY_TEXT: TextKey = TextKey::new("hexpick.history.body_text");
pub const HISTORY_LARGE_TEXT: TextKey = TextKey::new("hexpick.history.large_text");
pub const HISTORY_STRICTER: TextKey = TextKey::new("hexpick.history.stricter");
pub const HISTORY_NONE: TextKey = TextKey::new("hexpick.history.none");
pub const HISTORY_SECOND_MARK: TextKey = TextKey::new("hexpick.history.second_mark");
pub const HISTORY_FORMAT_HEX: TextKey = TextKey::new("hexpick.history.format_hex");
pub const HISTORY_FORMAT_RGB: TextKey = TextKey::new("hexpick.history.format_rgb");
pub const HISTORY_FORMAT_HSL: TextKey = TextKey::new("hexpick.history.format_hsl");
pub const HISTORY_RATIO: TemplateKey<1> = TemplateKey::new("hexpick.history.ratio", ["ratio"]);

/// What the history calls a star put on a colour, and one taken away.
/// `{colour}`: the colour as `#RRGGBB`.
pub const STEP_FAVOURITE_ADDED: TemplateKey<1> = TemplateKey::new("settings.step.favourite_added", ["colour"]);
pub const STEP_FAVOURITE_REMOVED: TemplateKey<1> = TemplateKey::new("settings.step.favourite_removed", ["colour"]);

/// On the status line: a change to Hexpick's file could not be saved, so it
/// holds until Hexway quits.
pub const SCREEN_TOOLS_NOT_SAVED: TextKey = TextKey::new("settings.screen_tools.not_saved");
/// The same, when the line that names the module is gone from its file.
pub const SCREEN_TOOLS_LOST_HEADER: TextKey = TextKey::new("settings.screen_tools.lost_header");
/// The same, when the file on disk cannot be read, so it is left as it is.
pub const SCREEN_TOOLS_UNREADABLE: TextKey = TextKey::new("settings.screen_tools.unreadable");
/// The same, when another program kept the file busy through every try.
pub const SCREEN_TOOLS_IN_USE: TextKey = TextKey::new("settings.screen_tools.in_use");
/// The four, for Hexspan's file.
pub const HEXSPAN_NOT_SAVED: TextKey = TextKey::new("settings.screen_tools.hexspan_not_saved");
pub const HEXSPAN_LOST_HEADER: TextKey = TextKey::new("settings.screen_tools.hexspan_lost_header");
pub const HEXSPAN_UNREADABLE: TextKey = TextKey::new("settings.screen_tools.hexspan_unreadable");
pub const HEXSPAN_IN_USE: TextKey = TextKey::new("settings.screen_tools.hexspan_in_use");
/// The four, for Hexsnap's file.
pub const HEXSNAP_NOT_SAVED: TextKey = TextKey::new("settings.screen_tools.hexsnap_not_saved");
pub const HEXSNAP_LOST_HEADER: TextKey = TextKey::new("settings.screen_tools.hexsnap_lost_header");
pub const HEXSNAP_UNREADABLE: TextKey = TextKey::new("settings.screen_tools.hexsnap_unreadable");
pub const HEXSNAP_IN_USE: TextKey = TextKey::new("settings.screen_tools.hexsnap_in_use");
/// The four, for Hexboard's file.
pub const HEXBOARD_NOT_SAVED: TextKey = TextKey::new("settings.screen_tools.hexboard_not_saved");
pub const HEXBOARD_LOST_HEADER: TextKey = TextKey::new("settings.screen_tools.hexboard_lost_header");
pub const HEXBOARD_UNREADABLE: TextKey = TextKey::new("settings.screen_tools.hexboard_unreadable");
pub const HEXBOARD_IN_USE: TextKey = TextKey::new("settings.screen_tools.hexboard_in_use");
