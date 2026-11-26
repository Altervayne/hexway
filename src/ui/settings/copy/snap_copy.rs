//! The words of Hexsnap's rows on the Screen tools page: its group and the
//! recording group under it, each row's label, help and search words, what
//! the Print Screen row says while Windows holds the key, what the folder
//! rows say of where they save now, and the countdown's choices. The
//! countdown's two names, Off and Other, are words; its seconds are numbers.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

pub const GROUP_HEXSNAP: TextKey = TextKey::new("settings.group.hexsnap");
const GROUP_RECORD: TextKey = TextKey::new("settings.group.hexsnap_record");

pub const SNAP_HOTKEY: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.snap_shortcut.label"),
    TextKey::new("settings.row.snap_shortcut.help"),
    TextKey::new("settings.row.snap_shortcut.keywords"),
)
.with_step(super::hotkey_copy::SNAP_HOTKEY_STEP);

pub const SNAP_PRINT_SCREEN: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.print_screen.label"),
    TextKey::new("settings.row.print_screen.help"),
    TextKey::new("settings.row.print_screen.keywords"),
)
.with_step(TextKey::new("settings.row.print_screen.step"));
/// Why the Print Screen switch waits: Windows keeps the key.
pub const PRINT_SCREEN_HELD: TextKey = TextKey::new("settings.row.print_screen.held");

pub const SNAP_PRINT_SCREEN_WINDOWS: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.print_screen_windows.label"),
    TextKey::new("settings.row.print_screen_windows.help"),
    TextKey::new("settings.row.print_screen_windows.keywords"),
);

pub const SNAP_SNIP_OPENS: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.snip_opens.label"),
    TextKey::new("settings.row.snip_opens.help"),
    TextKey::new("settings.row.snip_opens.keywords"),
)
.with_step(TextKey::new("settings.row.snip_opens.step"));
pub const SNIP_OPENS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.snip_opens.hexsnap"),
    TextKey::new("settings.choice.snip_opens.windows"),
];

pub const SNAP_SAVE_CAPTURES: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.save_captures.label"),
    TextKey::new("settings.row.save_captures.help"),
    TextKey::new("settings.row.save_captures.keywords"),
)
.with_step(TextKey::new("settings.row.save_captures.step"));

pub const SNAP_SAVE_FOLDER: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.save_folder.label"),
    TextKey::new("settings.row.save_folder.help"),
    TextKey::new("settings.row.save_folder.keywords"),
)
.with_step(TextKey::new("settings.row.save_folder.step"));
/// The help while the folder is known. `{folder}`: where captures go now.
pub const SAVE_FOLDER_NOW: TemplateKey<1> = TemplateKey::new("settings.row.save_folder.now", ["folder"]);

/// The help while the folder written in the file cannot be used. `{folder}`:
/// what is written.
pub const SAVE_FOLDER_REFUSED: TemplateKey<1> = TemplateKey::new("settings.row.save_folder.refused", ["folder"]);

pub const SNAP_AFTER_CAPTURE: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.after_capture.label"),
    TextKey::new("settings.row.after_capture.help"),
    TextKey::new("settings.row.after_capture.keywords"),
)
.with_step(TextKey::new("settings.row.after_capture.step"));
/// Open the editor, or copy and save with the chip.
pub const AFTER_CAPTURE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.after_capture.editor"),
    TextKey::new("settings.choice.after_capture.chip"),
];

pub const SNAP_FIND_CONTROLS: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.find_controls.label"),
    TextKey::new("settings.row.find_controls.help"),
    TextKey::new("settings.row.find_controls.keywords"),
)
.with_step(TextKey::new("settings.row.find_controls.step"));

/// Hexsnap's snapping row: Hexspan's label and step, its own help and search words.
pub const SNAP_SNAP_TO_EDGES: RowCopy = copy(
    GROUP_HEXSNAP,
    TextKey::new("settings.row.snap_to_edges.label"),
    TextKey::new("settings.row.snap_edges.help"),
    TextKey::new("settings.row.snap_edges.keywords"),
)
.with_step(super::screen_tools_copy::SNAP_TO_EDGES_STEP);

pub const SNAP_RECORD_FOLDER: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.record_folder.label"),
    TextKey::new("settings.row.record_folder.help"),
    TextKey::new("settings.row.record_folder.keywords"),
)
.with_step(TextKey::new("settings.row.record_folder.step"));
/// The help while the folder is known. `{folder}`: where recordings go now.
pub const RECORD_FOLDER_NOW: TemplateKey<1> = TemplateKey::new("settings.row.record_folder.now", ["folder"]);

pub const RECORD_FOLDER_REFUSED: TemplateKey<1> = TemplateKey::new("settings.row.record_folder.refused", ["folder"]);

/// The button that picks a folder.
pub const CHANGE_FOLDER_BUTTON: TextKey = TextKey::new("settings.button.change_folder");

pub const SNAP_COUNTDOWN: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.countdown.label"),
    TextKey::new("settings.row.countdown.help"),
    TextKey::new("settings.row.countdown.keywords"),
)
.with_step(TextKey::new("settings.row.countdown.step"));
/// None, three steps, then the way into a value of the person's own.
pub const COUNTDOWN_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.countdown.off"),
    TextKey::new("settings.choice.countdown.s3"),
    TextKey::new("settings.choice.countdown.s5"),
    TextKey::new("settings.choice.countdown.s10"),
    TextKey::new("settings.choice.countdown.other"),
];
/// A countdown of the person's own, as the last choice names it. `{value}`: whole seconds.
pub const COUNTDOWN_OWN: TemplateKey<1> = TemplateKey::new("settings.choice.countdown.own", ["value"]);
/// Under the countdown's field when what was written is no whole number from 0 to 30.
pub const COUNTDOWN_OUT_OF_RANGE: TextKey = TextKey::new("settings.row.countdown.out_of_range");

pub const SNAP_MICROPHONE: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.microphone.label"),
    TextKey::new("settings.row.microphone.help"),
    TextKey::new("settings.row.microphone.keywords"),
)
.with_step(TextKey::new("settings.row.microphone.step"));
/// Why the microphone's switch waits: Windows keeps apps from it, or there
/// is none.
pub const MICROPHONE_BLOCKED: TextKey = TextKey::new("settings.row.microphone.blocked");
pub const MICROPHONE_ABSENT: TextKey = TextKey::new("settings.row.microphone.absent");

pub const SNAP_SYSTEM_SOUND: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.system_sound.label"),
    TextKey::new("settings.row.system_sound.help"),
    TextKey::new("settings.row.system_sound.keywords"),
)
.with_step(TextKey::new("settings.row.system_sound.step"));
/// Why the system sound's switch waits while its track cannot be recorded.
pub const SOUND_LATER: TextKey = TextKey::new("settings.row.sound.later");

pub const SNAP_POINTER: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.pointer.label"),
    TextKey::new("settings.row.pointer.help"),
    TextKey::new("settings.row.pointer.keywords"),
)
.with_step(TextKey::new("settings.row.pointer.step"));

pub const SNAP_CLICKS: RowCopy = copy(
    GROUP_RECORD,
    TextKey::new("settings.row.clicks.label"),
    TextKey::new("settings.row.clicks.help"),
    TextKey::new("settings.row.clicks.keywords"),
)
.with_step(TextKey::new("settings.row.clicks.step"));

/// What the history calls a folder picked for captures, and for recordings.
/// `{folder}`: the folder.
pub const STEP_SAVE_FOLDER: TemplateKey<1> = TemplateKey::new("settings.step.save_folder", ["folder"]);
pub const STEP_RECORD_FOLDER: TemplateKey<1> = TemplateKey::new("settings.step.record_folder", ["folder"]);
/// What the history calls a countdown chosen on the pre-record bar and
/// remembered. `{seconds}`: whole seconds.
pub const STEP_COUNTDOWN_REMEMBERED: TemplateKey<1> =
    TemplateKey::new("settings.step.countdown_remembered", ["seconds"]);
/// On the status line: the folder picked is one Hexway's programs keep their
/// own files in, so it was not used.
pub const SNAP_FOLDER_NOT_USED: TextKey = TextKey::new("settings.screen_tools.folder_refused");

/// Atop the recording group's card: what a recording holds.
pub const RECORD_GROUP_NOTE: TextKey = TextKey::new("settings.group_note.hexsnap_record");
