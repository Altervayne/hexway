//! The words of the editor window: its caption by the record's kind, the
//! first-open line, the running line and why Test run waits, a routine with
//! no step, the Quick command chip's reason, an open step's groups and
//! actions, each step's station during a run, Done and Close, a record gone
//! from the file, the bar's line after a delete, and the hive editor's own
//! rows.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

pub const CAPTION_ROUTINE: TemplateKey<1> = TemplateKey::new("editor.caption.routine", ["name"]);
pub const CAPTION_COMMAND: TemplateKey<1> = TemplateKey::new("editor.caption.command", ["name"]);
pub const CAPTION_HIVE: TemplateKey<1> = TemplateKey::new("editor.caption.hive", ["name"]);
pub const FIRST_OPEN: TextKey = TextKey::new("editor.first_open");
pub const NAME_HELP: TextKey = TextKey::new("editor.row.name.help");
/// Why a routine not written yet takes no shortcut.
pub const NAME_FIRST: TextKey = TextKey::new("editor.row.hotkey.name_first");
pub const RUNNING_LINE: TextKey = TextKey::new("editor.running");
pub const ALREADY_RUNNING: TextKey = TextKey::new("editor.already_running");
pub const ADD_STEP_FIRST: TextKey = TextKey::new("editor.add_step_first");
pub const NO_STEPS: TextKey = TextKey::new("editor.no_steps");
pub const NO_COMMANDS: TextKey = TextKey::new("editor.no_commands");
pub const CHIP_REASON: TemplateKey<2> = TemplateKey::new("editor.chip_reason", ["chip", "reason"]);
pub const GONE_ROUTINE: TextKey = TextKey::new("editor.gone_routine");
pub const GONE_COMMAND: TextKey = TextKey::new("editor.gone_command");
pub const GONE_HIVE: TextKey = TextKey::new("editor.gone_hive");
pub const DELETED_ROUTINE: TemplateKey<1> = TemplateKey::new("editor.deleted_routine", ["name"]);
pub const DELETED_COMMAND: TemplateKey<1> = TemplateKey::new("editor.deleted_command", ["name"]);
pub const DONE_BUTTON: TextKey = TextKey::new("editor.button.done");
pub const CLOSE_BUTTON: TextKey = TextKey::new("editor.button.close");
pub const STOP_BUTTON: TextKey = TextKey::new("run_chip.stop");
pub const RETRY_BUTTON: TextKey = TextKey::new("run_chip.retry");
pub const SKIP_BUTTON: TextKey = TextKey::new("run_chip.skip");

/// An open step's two groups: what it runs, then its window.
pub const FIELDS_RUNS: TextKey = TextKey::new("editor.fields.runs");
pub const FIELDS_WINDOW: TextKey = TextKey::new("editor.fields.window");

/// An open step's actions, in their order at its foot.
pub const STEP_ACTION_WORDS: [TextKey; 5] = [
    TextKey::new("editor.action.add_after"),
    TextKey::new("editor.action.move_up"),
    TextKey::new("editor.action.move_down"),
    TextKey::new("editor.action.duplicate"),
    TextKey::new("editor.action.remove"),
];

/// A step's station during a run, in words.
pub const STATION_WAITING: TextKey = TextKey::new("editor.station.waiting");
pub const STATION_RUNNING: TextKey = TextKey::new("editor.station.running");
pub const STATION_DONE: TextKey = TextKey::new("editor.station.done");
pub const STATION_FAILED: TextKey = TextKey::new("editor.station.failed");
pub const STATION_PAUSED: TextKey = TextKey::new("editor.station.paused");

/// A row of the editor window whose words are these alone.
const fn record_row(group: TextKey, label: TextKey) -> RowCopy {
    RowCopy {
        group,
        label: Some(label),
        help: None,
        keywords: TextKey::new("editor.keywords"),
        step: None,
        detail: None,
    }
}

pub const RUNNING: RowCopy = record_row(super::GROUP_ROUTINE, RUNNING_LINE);
pub const WHAT_IT_DOES: RowCopy = record_row(super::GROUP_STEPS, FIELDS_RUNS);
pub const ITS_WINDOW: RowCopy = record_row(super::GROUP_STEPS, FIELDS_WINDOW);
pub const AFTER_CHIPS: RowCopy = record_row(super::GROUP_STEPS, STEP_ACTION_WORDS[0]);

/// Settings' Routines page: its two lists.
pub const GROUP_ROUTINES: TextKey = TextKey::new("editor.group.routines");
pub const GROUP_COMMANDS: TextKey = TextKey::new("editor.group.commands");

// The hive editor's rows that only its window shows.
const GROUP_OPEN_HIVE: TextKey = TextKey::new("settings.group.open_hive");
const GROUP_BEHAVIOUR: TextKey = TextKey::new("settings.group.behaviour");
pub const HIVE_ICON: RowCopy = copy(
    GROUP_OPEN_HIVE,
    TextKey::new("settings.row.hive_icon.label"),
    TextKey::new("settings.row.hive_icon.help"),
    TextKey::new("settings.row.hive_icon.keywords"),
);
pub const HIVE_ICON_BUTTON: TextKey = TextKey::new("hive.naming.icon");
pub const HIVE_SHORTCUT: RowCopy = copy(
    GROUP_BEHAVIOUR,
    TextKey::new("editor.row.hotkey.label"),
    TextKey::new("settings.row.hive_hotkey.help"),
    TextKey::new("settings.row.hive_hotkey.keywords"),
);
pub const HIVE_REOPENS: RowCopy = copy(
    GROUP_BEHAVIOUR,
    TextKey::new("settings.row.hive_reopens.label"),
    TextKey::new("settings.row.hive_reopens.help"),
    TextKey::new("settings.row.hive_reopens.keywords"),
);
pub const REOPENS_NONE: TextKey = TextKey::new("settings.row.hive_reopens.none");
pub const ADD_OPEN_WINDOW: TextKey = TextKey::new("settings.button.add_open_window");
pub const HIVE_OTHER_SCREENS: TextKey = TextKey::new("settings.row.hive_arrangement.other_screens");
/// Why a hive cannot be deleted, as its plate's menu says it too.
pub const HIVE_IN_USE: TemplateKey<1> = TemplateKey::new("hive.menu.used_by", ["routine"]);
pub const HIVE_DELETE_QUESTION: TextKey = TextKey::new("hive.menu.delete_question");
