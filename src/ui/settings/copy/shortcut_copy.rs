//! The words of the Keyboard page's list of every shortcut: the page's own
//! lines, the group headings, the states a shortcut can be in, the names of
//! the shortcuts a state points at, and the label and help of each fixed key
//! the tables list.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

/// The search-only row that lets Settings search find the page.
pub const SHORTCUT_LIST: RowCopy = copy(
    TextKey::new("settings.shortcut_list.group_hexway"),
    TextKey::new("settings.row.shortcut_list.label"),
    TextKey::new("settings.row.shortcut_list.help"),
    TextKey::new("settings.row.shortcut_list.keywords"),
);
/// What search finds a generated row by.
pub const SHORTCUT_ROW_KEYWORDS: TextKey = TextKey::new("settings.shortcut_list.row_keywords");

pub const SHORTCUT_INTRO: TextKey = TextKey::new("settings.shortcut_list.intro");
pub const SHORTCUT_SEARCH_PLACEHOLDER: TextKey = TextKey::new("settings.shortcut_list.search_placeholder");
pub const SHORTCUT_FIND_BY_KEYS: TextKey = TextKey::new("settings.shortcut_list.find_by_keys");
pub const SHORTCUT_LISTENING: TextKey = TextKey::new("settings.shortcut_list.listening");
pub const SHORTCUT_SHOWING_FOR: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.showing_for", ["chord"]);
pub const SHORTCUT_NOTHING_USES: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.nothing_uses", ["chord"]);
pub const SHORTCUT_NOTHING_USES_NOTE: TextKey = TextKey::new("settings.shortcut_list.nothing_uses_note");
pub const SHORTCUT_NO_MATCH: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.no_match", ["query"]);
pub const SHORTCUT_FILTERS: [TextKey; 3] = [
    TextKey::new("settings.shortcut_list.filter_all"),
    TextKey::new("settings.shortcut_list.filter_change"),
    TextKey::new("settings.shortcut_list.filter_attention"),
];
pub const SHORTCUT_NOTHING_ATTENTION: TextKey = TextKey::new("settings.shortcut_list.nothing_attention");
pub const SHORTCUT_NOTHING_ATTENTION_NOTE: TextKey = TextKey::new("settings.shortcut_list.nothing_attention_note");
/// Between a shortcut's alternative keys.
pub const SHORTCUT_OR: TextKey = TextKey::new("settings.shortcut_list.or");

/// The groups' headings, in the order the page lists them.
pub const GROUP_HEADINGS: [TextKey; 10] = [
    TextKey::new("settings.shortcut_list.group_hexway"),
    TextKey::new("settings.shortcut_list.group_start"),
    TextKey::new("settings.shortcut_list.group_hives"),
    TextKey::new("settings.shortcut_list.group_routines"),
    TextKey::new("settings.shortcut_list.group_hexspan"),
    TextKey::new("settings.shortcut_list.group_hexpick"),
    TextKey::new("settings.shortcut_list.group_hexsnap"),
    TextKey::new("settings.shortcut_list.group_hexboard"),
    TextKey::new("settings.shortcut_list.group_windows"),
    TextKey::new("settings.shortcut_list.group_converter"),
];
/// Hexsnap's hotkey line: what it does, and why it is not changed here.
pub const SNAP_HOTKEY_LABEL: TextKey = TextKey::new("settings.shortcut_list.snap_hotkey");
pub const SNAP_HOTKEY_HELP: TextKey = TextKey::new("settings.shortcut_list.snap_hotkey_help");
/// Hexboard's hotkey line.
pub const BOARD_HOTKEY_LABEL: TextKey = TextKey::new("settings.shortcut_list.board_hotkey");
pub const BOARD_HOTKEY_HELP: TextKey = TextKey::new("settings.shortcut_list.board_hotkey_help");
pub const WHILE_START_IS_OPEN: TextKey = TextKey::new("settings.shortcut_list.while_start");
pub const WHILE_THE_CONVERTER_IS_OPEN: TextKey = TextKey::new("settings.shortcut_list.while_converter");
pub const WHILE_THE_TOOL_IS_OPEN: TextKey = TextKey::new("settings.shortcut_list.while_tool");

/// The line under a shortcut that is not simply working.
pub const STATE_CLASH_KEPT: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.state_clash_kept", ["other"]);
pub const STATE_CLASH_LOST: TemplateKey<2> =
    TemplateKey::new("settings.shortcut_list.state_clash_lost", ["other", "chord"]);
pub const STATE_TAKEN_BY_APP: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.state_taken_by_app", ["chord"]);
pub const STATE_REFUSED: TemplateKey<2> =
    TemplateKey::new("settings.shortcut_list.state_refused", ["chord", "reason"]);
pub const STATE_PENDING: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.state_pending", ["chord"]);
pub const STATE_WAITS_FOR_TRAY: TemplateKey<1> =
    TemplateKey::new("settings.shortcut_list.state_waits_for_tray", ["chord"]);
pub const STATE_WAITS_FOR_DOCK: TemplateKey<1> =
    TemplateKey::new("settings.shortcut_list.state_waits_for_dock", ["chord"]);
pub const STATE_WAITS_TO_RUN: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.state_waits_to_run", ["chord"]);
pub const STATE_SHADOWED_TOOL: TemplateKey<2> =
    TemplateKey::new("settings.shortcut_list.state_shadowed_tool", ["other", "chord"]);
pub const STATE_SHADOWED_WINDOW: TemplateKey<2> =
    TemplateKey::new("settings.shortcut_list.state_shadowed_window", ["other", "chord"]);
pub const BADGE_INACTIVE: TextKey = TextKey::new("settings.shortcut_list.badge_inactive");
pub const BADGE_NOT_WORKING: TextKey = TextKey::new("settings.shortcut_list.badge_not_working");

/// What a state points at, by name (Start, Put windows back, Quiet mode and
/// the tray's are the setup file's).
pub const HOLDER_MEASURE: TextKey = TextKey::new("settings.shortcut_list.holder_measure");
pub const HOLDER_PICK: TextKey = TextKey::new("settings.shortcut_list.holder_pick");
pub const HOLDER_SNAP: TextKey = TextKey::new("settings.shortcut_list.holder_snap");
pub const HOLDER_BOARD: TextKey = TextKey::new("settings.shortcut_list.holder_board");
pub const HOLDER_HIVE: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.holder_hive", ["name"]);
pub const HOLDER_ROUTINE: TemplateKey<1> = TemplateKey::new("settings.shortcut_list.holder_routine", ["name"]);

/// A routine's shortcut row; its label is the routine's own name.
pub const ROUTINE_HELP: TextKey = TextKey::new("settings.shortcut_list.routine_help");

/// While Find by keys waits and the key pressed cannot be read.
pub const SHORTCUT_UNREAD: TextKey = TextKey::new("settings.shortcut_list.find_unread");
/// The field's placeholder while it has the focus.
pub const SHORTCUT_SEARCH_FOCUSED: TextKey = TextKey::new("settings.shortcut_list.search_placeholder_focused");
/// The line under Start's, the hives' and the screen tools' shortcut rows
/// that leads to the list.
pub const SHORTCUT_SEE_ALL: TextKey = TextKey::new("settings.shortcut_list.see_all");

/// The help of a fixed key that has none of its own.
pub const BUILT_INTO: TextKey = TextKey::new("settings.shortcut_list.built_into");
/// The Windows key chords Hexway takes, and when.
pub const WIN_TAP: TextKey = TextKey::new("settings.shortcut_list.win_tap");
pub const WIN_NUMBER: TextKey = TextKey::new("settings.shortcut_list.win_number");
pub const WIN_TRAY: TextKey = TextKey::new("settings.shortcut_list.win_tray");
pub const WIN_TASKBAR: TextKey = TextKey::new("settings.shortcut_list.win_taskbar");
pub const WIN_QUICK_LINK: TextKey = TextKey::new("settings.shortcut_list.win_quick_link");
pub const WIN_HELP: TextKey = TextKey::new("settings.shortcut_list.win_help");
pub const STATE_WAITS_FOR_WINDOWS: TextKey = TextKey::new("settings.shortcut_list.state_waits_for_windows");

/// The keys the lists name that the catalog had no word for.
pub const KEY_UP: TextKey = TextKey::new("key.up");
pub const KEY_DOWN: TextKey = TextKey::new("key.down");
pub const KEY_BACKSPACE: TextKey = TextKey::new("key.backspace");

/// A fixed key's words: its id in the tables, its label and its help.
#[derive(Clone, Copy, Debug)]
pub struct TableWords {
    pub id: &'static str,
    pub label: TextKey,
    pub help: Option<TextKey>,
}

const fn words(id: &'static str, label: TextKey, help: Option<TextKey>) -> TableWords {
    TableWords { id, label, help }
}

/// The help of keys found by their place on the keyboard.
const BY_PLACE: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_by_place"));
const CANCEL_HELP: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_cancel"));
const ZOOM_HELP: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_zoom"));
const SNAP_CANCEL_HELP: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_snap_cancel"));
const IN_SETTINGS: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_in_settings"));
const IN_EDITOR: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_in_editor"));
const IN_VIDEO: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_in_video"));
const CONVERTER_CLOSE_HELP: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_converter_close"));
const CONVERTER_COPY_HELP: Option<TextKey> = Some(TextKey::new("settings.shortcut_list.help_converter_copy"));

/// The label and help of every tool key and surface key.
pub const TABLE_WORDS: [TableWords; 56] = [
    words("tool.cancel", TextKey::new("settings.shortcut_list.tool_cancel"), CANCEL_HELP),
    words("span.copy", TextKey::new("settings.shortcut_list.span_copy"), None),
    words("tool.move", TextKey::new("settings.shortcut_list.tool_move"), None),
    words("tool.move_far", TextKey::new("settings.shortcut_list.tool_move_far"), None),
    words("span.next_mode", TextKey::new("settings.shortcut_list.span_next_mode"), None),
    words("span.spacing", TextKey::new("settings.shortcut_list.span_spacing"), BY_PLACE),
    words("span.line", TextKey::new("settings.shortcut_list.span_line"), None),
    words("span.box", TextKey::new("settings.shortcut_list.span_box"), None),
    words("span.snap", TextKey::new("settings.shortcut_list.span_snap"), None),
    words("span.skip_snap", TextKey::new("settings.shortcut_list.snap_skip_snap"), None),
    words("span.loupe", TextKey::new("settings.shortcut_list.span_loupe"), None),
    words("tool.zoom", TextKey::new("settings.shortcut_list.tool_zoom"), ZOOM_HELP),
    words("pick.pick", TextKey::new("settings.shortcut_list.pick_pick"), None),
    words("pick.refresh", TextKey::new("settings.shortcut_list.pick_refresh"), None),
    words("snap.cancel", TextKey::new("settings.shortcut_list.snap_cancel"), SNAP_CANCEL_HELP),
    words("snap.capture", TextKey::new("settings.shortcut_list.snap_capture"), None),
    words("snap.move", TextKey::new("settings.shortcut_list.tool_move"), None),
    words("snap.move_far", TextKey::new("settings.shortcut_list.tool_move_far"), None),
    words("snap.next_mode", TextKey::new("settings.shortcut_list.span_next_mode"), None),
    words("snap.previous_mode", TextKey::new("settings.shortcut_list.snap_previous_mode"), None),
    words("snap.mode", TextKey::new("settings.shortcut_list.snap_mode"), BY_PLACE),
    words("snap.kind", TextKey::new("settings.shortcut_list.snap_kind"), None),
    words("snap.snap", TextKey::new("settings.shortcut_list.span_snap"), None),
    words("snap.level", TextKey::new("settings.shortcut_list.snap_level"), None),
    words("snap.skip_snap", TextKey::new("settings.shortcut_list.snap_skip_snap"), None),
    words("snap.anchor", TextKey::new("settings.shortcut_list.snap_anchor"), None),
    words("snap.loupe", TextKey::new("settings.shortcut_list.span_loupe"), None),
    words("snap.zoom", TextKey::new("settings.shortcut_list.tool_zoom"), ZOOM_HELP),
    words("start.open_result", TextKey::new("settings.shortcut_list.start_open_result"), None),
    words("start.open_converter", TextKey::new("settings.shortcut_list.start_open_converter"), None),
    words("start.move", TextKey::new("settings.shortcut_list.start_move"), None),
    words("start.back", TextKey::new("settings.shortcut_list.start_back"), None),
    words("start.next_panel", TextKey::new("settings.shortcut_list.start_next_panel"), None),
    words("start.rename", TextKey::new("settings.shortcut_list.start_rename"), None),
    words("start.nudge", TextKey::new("settings.shortcut_list.start_nudge"), None),
    words("settings.find", TextKey::new("settings.shortcut_list.settings_find"), IN_SETTINGS),
    words("settings.undo", TextKey::new("settings.shortcut_list.settings_undo"), IN_SETTINGS),
    words("settings.redo", TextKey::new("settings.shortcut_list.settings_redo"), IN_SETTINGS),
    words("settings.back", TextKey::new("settings.shortcut_list.settings_back"), IN_SETTINGS),
    words("settings.forward", TextKey::new("settings.shortcut_list.settings_forward"), IN_SETTINGS),
    words("editor.duplicate", TextKey::new("settings.shortcut_list.editor_duplicate"), IN_EDITOR),
    words("editor.close", TextKey::new("settings.shortcut_list.editor_close"), IN_EDITOR),
    words("video.play", TextKey::new("settings.shortcut_list.video_play"), IN_VIDEO),
    words("video.step", TextKey::new("settings.shortcut_list.video_step"), IN_VIDEO),
    words("video.jump", TextKey::new("settings.shortcut_list.video_jump"), IN_VIDEO),
    words("video.to_start", TextKey::new("settings.shortcut_list.video_to_start"), IN_VIDEO),
    words("video.to_end", TextKey::new("settings.shortcut_list.video_to_end"), IN_VIDEO),
    words("video.mark_in", TextKey::new("settings.shortcut_list.video_mark_in"), IN_VIDEO),
    words("video.mark_out", TextKey::new("settings.shortcut_list.video_mark_out"), IN_VIDEO),
    words("video.cut", TextKey::new("settings.shortcut_list.video_cut"), IN_VIDEO),
    words("video.mute", TextKey::new("settings.shortcut_list.video_mute"), IN_VIDEO),
    words("converter.close", TextKey::new("settings.shortcut_list.converter_close"), CONVERTER_CLOSE_HELP),
    words("converter.copy", TextKey::new("settings.shortcut_list.converter_copy"), CONVERTER_COPY_HELP),
    words("converter.swap", TextKey::new("settings.shortcut_list.converter_swap"), None),
    words("converter.category", TextKey::new("settings.shortcut_list.converter_category"), None),
    words("converter.search", TextKey::new("settings.shortcut_list.converter_search"), None),
];
