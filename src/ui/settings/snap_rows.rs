//! Hexsnap's page: its rows, read from and written to its own file, what each
//! shows from the model's Hexsnap facts, why Print Screen and a sound switch
//! wait, where the folder rows say they save now, and the countdown, whose last
//! choice opens a field for a value of the person's own. A choice here makes a
//! change to Hexsnap's file through its key table; its Undo walks that file's
//! history alone.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::{SettingsAction, SettingsOutcome, StepRow};
use super::row_rule::Reason;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row, spec_of};
use super::values::choice_step;
use crate::config::{CaptureAfter, HexsnapKey, SnipOpens, StoreOperation, countdown_operation};
use crate::locale::Catalog;
use crate::screen_tools::{MicrophoneAccess, Track};
use crate::ui::copy::Phrase;

/// Hexsnap's own rows, its recordings', and its two about the history.
pub(super) const HEXSNAP: &[RowSpec] = &[
    row(RowId::SnapHotkey, copy::SNAP_HOTKEY, None, Control::Hotkey),
    row(RowId::PrintScreen, copy::SNAP_PRINT_SCREEN, None, ON_OFF),
    row(RowId::PrintScreenWindows, copy::SNAP_PRINT_SCREEN_WINDOWS, None, Control::Button(copy::OPEN_WINDOWS_SETTINGS)),
    row(RowId::SnipOpens, copy::SNAP_SNIP_OPENS, None, Control::Segmented(copy::SNIP_OPENS_CHOICES)),
    row(RowId::SaveCaptures, copy::SNAP_SAVE_CAPTURES, None, ON_OFF),
    row(RowId::SaveFolder, copy::SNAP_SAVE_FOLDER, None, Control::Button(copy::CHANGE_FOLDER_BUTTON)),
    row(RowId::AfterCapture, copy::SNAP_AFTER_CAPTURE, None, Control::Segmented(copy::AFTER_CAPTURE_CHOICES)),
    row(RowId::FindControls, copy::SNAP_FIND_CONTROLS, None, ON_OFF),
    row(RowId::HexsnapSnapToEdges, copy::SNAP_SNAP_TO_EDGES, None, ON_OFF),
    row(RowId::RecordFolder, copy::SNAP_RECORD_FOLDER, None, Control::Button(copy::CHANGE_FOLDER_BUTTON)),
    row(RowId::Countdown, copy::SNAP_COUNTDOWN, None, Control::Segmented(copy::COUNTDOWN_CHOICES)),
    row(RowId::Microphone, copy::SNAP_MICROPHONE, None, ON_OFF),
    row(RowId::SystemSound, copy::SNAP_SYSTEM_SOUND, None, ON_OFF),
    row(RowId::Pointer, copy::SNAP_POINTER, None, ON_OFF),
    row(RowId::Clicks, copy::SNAP_CLICKS, None, ON_OFF),
    row(RowId::KeepHistoryText, copy::KEEP_TEXT, None, ON_OFF),
    row(RowId::ClipboardImages, copy::CLIPBOARD_IMAGES, None, Control::Value),
];

/// What Snip opens, in the row's order.
const SNIPS: [SnipOpens; 2] = [SnipOpens::Hexsnap, SnipOpens::Windows];
/// What a capture opens after it, in the row's order.
const AFTERS: [CaptureAfter; 2] = [CaptureAfter::Editor, CaptureAfter::Chip];
/// The countdowns the row offers by name, in its order; a fifth choice opens
/// the field.
const COUNTDOWNS: [u32; 4] = [0, 3, 5, 10];
/// The choice that opens the field.
const OTHER: usize = COUNTDOWNS.len();

/// The option chosen in `id`'s segmented control.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    let snap = &model.screen_tools.snap.settings;
    match id {
        RowId::SnipOpens => SNIPS.iter().position(|opens| *opens == snap.capture.snip_opens),
        RowId::AfterCapture => AFTERS.iter().position(|after| *after == snap.capture.after),
        RowId::Countdown => Some(COUNTDOWNS.iter().position(|seconds| *seconds == snap.record.countdown).unwrap_or(OTHER)),
        _ => None,
    }
}

/// The countdown, when it is none of the four the row names.
pub(super) fn custom_countdown(model: &SettingsModel) -> Option<u32> {
    let seconds = model.screen_tools.snap.settings.record.countdown;
    (!COUNTDOWNS.contains(&seconds)).then_some(seconds)
}

/// Whether the countdown's field shows beside its choices: a value of the
/// person's own stands, or the field was asked for.
pub(super) fn countdown_field_shown(model: &SettingsModel) -> bool {
    model.screen_tools.snap.countdown_field || custom_countdown(model).is_some()
}

/// The words of the countdown's last choice: the value of the person's own,
/// else the way to write one.
pub(super) fn own_countdown_name(model: &SettingsModel, catalog: &Catalog) -> Option<String> {
    custom_countdown(model).map(|seconds| catalog.fill(copy::COUNTDOWN_OWN, [&seconds.to_string()]))
}

/// Whether `id`'s switch is on.
pub(super) fn toggled(model: &SettingsModel, id: RowId) -> bool {
    let snap = &model.screen_tools.snap.settings;
    match id {
        RowId::PrintScreen => snap.capture.print_screen,
        RowId::SaveCaptures => snap.capture.save,
        RowId::FindControls => snap.capture.find_controls,
        RowId::HexsnapSnapToEdges => snap.capture.snap,
        // Drawn off while its track cannot be recorded, whatever the file
        // says; before the devices are read, as the file says.
        RowId::Microphone => {
            let access = model.screen_tools.snap.sound.microphone;
            snap.record.microphone && matches!(access, MicrophoneAccess::Ready | MicrophoneAccess::Unknown)
        }
        RowId::SystemSound => snap.record.system_sound && model.screen_tools.snap.sound.has(Track::SystemSound),
        RowId::Pointer => snap.record.pointer,
        RowId::Clicks => snap.record.clicks,
        RowId::KeepHistoryText => snap.keep_text,
        _ => false,
    }
}

/// Hexsnap's shortcut, as the model holds it.
pub(super) fn hotkey_of(model: &SettingsModel, id: RowId) -> Option<crate::config::HotkeySetting> {
    (id == RowId::SnapHotkey).then_some(model.screen_tools.snap.settings.capture.hotkey)
}

/// Whether row `id` shows: the Windows page that holds Print Screen only
/// while it does, and the way to the history window only where there is one.
pub(super) fn shown(model: &SettingsModel, id: RowId) -> bool {
    let snap = &model.screen_tools.snap;
    match id {
        RowId::PrintScreenWindows => snap.windows_holds_print_screen,
        RowId::ManageHistory => !snap.history_link_hidden,
        _ => true,
    }
}

/// Why row `id` waits: Windows keeps Print Screen, Windows blocks the
/// microphone or there is none, or its sound track cannot be recorded.
pub(super) fn reason(model: &SettingsModel, id: RowId) -> Option<Reason> {
    let snap = &model.screen_tools.snap;
    let held = |text| Some(Reason { text, link: None, holds: true });
    match (id, snap.sound.microphone) {
        (RowId::PrintScreen, _) if snap.windows_holds_print_screen => held(copy::PRINT_SCREEN_HELD),
        (RowId::Microphone, MicrophoneAccess::Blocked) => held(copy::MICROPHONE_BLOCKED),
        (RowId::Microphone, MicrophoneAccess::Absent) => held(copy::MICROPHONE_ABSENT),
        (RowId::SystemSound, _) if !snap.sound.system_sound => held(copy::SOUND_LATER),
        _ => None,
    }
}

/// The note atop the recording group's card.
pub(super) fn group_note(id: RowId) -> Option<Reason> {
    (id == RowId::RecordFolder).then_some(Reason { text: copy::RECORD_GROUP_NOTE, link: None, holds: false })
}

/// A folder row's help, naming where it saves now.
pub(super) fn help(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let snap = &model.screen_tools.snap;
    let (key, folder) = match (id, snap.save_folder_refused, snap.record_folder_refused) {
        (RowId::SaveFolder, true, _) => (copy::SAVE_FOLDER_REFUSED, &snap.save_folder),
        (RowId::RecordFolder, _, true) => (copy::RECORD_FOLDER_REFUSED, &snap.record_folder),
        (RowId::SaveFolder, ..) => (copy::SAVE_FOLDER_NOW, &snap.save_folder),
        (RowId::RecordFolder, ..) => (copy::RECORD_FOLDER_NOW, &snap.record_folder),
        _ => return None,
    };
    (!folder.is_empty()).then(|| catalog.fill(key, [folder]))
}

/// The file key `id`'s switch writes.
fn switch_key(id: RowId) -> Option<HexsnapKey> {
    Some(match id {
        RowId::PrintScreen => HexsnapKey::PrintScreen,
        RowId::SaveCaptures => HexsnapKey::Save,
        RowId::FindControls => HexsnapKey::FindControls,
        RowId::HexsnapSnapToEdges => HexsnapKey::Snap,
        RowId::Microphone => HexsnapKey::Microphone,
        RowId::SystemSound => HexsnapKey::SystemSound,
        RowId::Pointer => HexsnapKey::Pointer,
        RowId::Clicks => HexsnapKey::Clicks,
        RowId::KeepHistoryText => HexsnapKey::KeepText,
        _ => return None,
    })
}

/// A change of Hexsnap's file: its name for the history, and the operation.
pub(super) type Change = (Phrase, StoreOperation);

impl SettingsView {
    /// The change choosing option `index` of Hexsnap's `row` makes.
    pub(super) fn snap_choice_change(&self, row: RowId, index: usize) -> Option<Change> {
        let spec = spec_of(row)?;
        let Control::Segmented(labels) = spec.control else {
            return None;
        };
        let operation = match row {
            RowId::SnipOpens => HexsnapKey::SnipOpens.operation(SNIPS.get(index)?.token()),
            RowId::AfterCapture => HexsnapKey::After.operation(AFTERS.get(index)?.token()),
            RowId::Countdown => countdown_operation(*COUNTDOWNS.get(index)?),
            _ => return None,
        };
        Some((choice_step(spec.step?).with_copy("choice", *labels.get(index)?), operation))
    }

    /// The change flipping Hexsnap's switch `row` makes.
    pub(super) fn snap_toggle_change(&self, row: RowId) -> Option<Change> {
        let on = !toggled(&self.model, row);
        let operation = switch_key(row)?.operation(if on { "true" } else { "false" });
        let step = if on { copy::STEP_ON } else { copy::STEP_OFF };
        Some((Phrase::new(step).with_copy("setting", spec_of(row)?.step?), operation))
    }

    /// The choice that opens the countdown's field: the field takes the focus.
    pub(super) fn open_countdown_field(&mut self) -> SettingsOutcome {
        self.model.screen_tools.snap.countdown_field = true;
        self.begin_field(Some(RowId::Countdown))
    }

    /// What the countdown's field starts from: the value of the person's own.
    pub(super) fn countdown_text(&self) -> String {
        custom_countdown(&self.model).map(|seconds| seconds.to_string()).unwrap_or_default()
    }

    /// The change `text`, written in the countdown's field, makes: a whole
    /// number of seconds from 0 to 30, else a refusal under the row.
    pub(super) fn apply_countdown_field(&mut self, text: &str) -> Option<SettingsOutcome> {
        let text = text.trim();
        self.model.screen_tools.snap.countdown_field = false;
        if text.is_empty() || self.model.screen_tools.snap.settings.record.countdown.to_string() == text {
            return None;
        }
        match text.parse::<u32>() {
            Ok(seconds) if seconds <= 30 => {
                let label = choice_step(spec_of(RowId::Countdown)?.step?).with("choice", seconds.to_string());
                Some(SettingsOutcome::action(SettingsAction::ScreenTool {
                    label,
                    operation: countdown_operation(seconds),
                    coalesce: Some(StepRow(RowId::Countdown)),
                }))
            }
            _ => {
                self.model.screen_tools.snap.countdown_field = true;
                self.note = Some((RowId::Countdown, Phrase::new(copy::COUNTDOWN_OUT_OF_RANGE)));
                Some(SettingsOutcome::redraw(true))
            }
        }
    }

    /// The field was left with Esc: it closes unless a value stands.
    pub(super) fn close_countdown_field(&mut self) {
        self.model.screen_tools.snap.countdown_field = false;
    }
}
