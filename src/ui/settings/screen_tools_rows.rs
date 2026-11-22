//! The Screen tools page: Hexpick's shortcut and copy format, Hexspan's
//! shortcut, unit and edge snapping, and Hexsnap's rows and its recording
//! rows (`snap_rows`). Ordinary rows on the settings frame whose keys live in
//! each tool's own file: a choice here makes a change to that file through its
//! key table and never a key of Hexway's `settings.ini`, and its Undo walks
//! the history of that file alone.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::{HotkeyTarget, SettingsAction, SettingsOutcome, StepRow};
use super::rows::{Control, ON_OFF, RowId, RowSpec, row, spec_of};
use super::target::Target;
use super::values::choice_step;
use crate::config::{CopyFormat, HexpickKey, HotkeySetting, RulerUnit};
use crate::ui::copy::Phrase;

/// The copy formats, in the row's order.
const FORMATS: [CopyFormat; 3] = [CopyFormat::Hex, CopyFormat::Rgb, CopyFormat::Hsl];
/// The units, in the row's order.
const UNITS: [RulerUnit; 2] = [RulerUnit::Px, RulerUnit::Dip];

pub(super) const SCREEN_TOOLS: &[RowSpec] = &[
    row(RowId::PickHotkey, copy::PICK_HOTKEY, None, Control::Hotkey),
    row(RowId::CopyFormat, copy::COPY_FORMAT, None, Control::Segmented(copy::COPY_FORMAT_CHOICES)),
    row(RowId::MeasureHotkey, copy::MEASURE_HOTKEY, None, Control::Hotkey),
    row(RowId::RulerUnit, copy::RULER_UNIT, None, Control::Segmented(copy::RULER_UNIT_CHOICES)),
    row(RowId::SnapToEdges, copy::SNAP_TO_EDGES, None, ON_OFF),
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
    row(RowId::ManageHistory, copy::CLEAR_HISTORY, None, Control::Button(copy::MANAGE_HISTORY_BUTTON)),
];

/// Whether `id` is a row of this page.
pub(in crate::ui) fn is_screen_tools_row(id: RowId) -> bool {
    SCREEN_TOOLS.iter().any(|spec| spec.id == id)
}

/// The option chosen in `id`'s segmented control.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    let settings = &model.screen_tools.settings;
    match id {
        RowId::CopyFormat => FORMATS.iter().position(|format| *format == settings.picker.copy_format),
        RowId::RulerUnit => UNITS.iter().position(|unit| *unit == settings.ruler.unit),
        _ => super::snap_rows::chosen(model, id),
    }
}

/// Whether `id`'s switch is on.
pub(super) fn toggled(model: &SettingsModel, id: RowId) -> bool {
    match id {
        RowId::SnapToEdges => model.screen_tools.settings.ruler.snap,
        _ => super::snap_rows::toggled(model, id),
    }
}

/// The shortcut `id` holds.
pub(super) fn hotkey_of(model: &SettingsModel, id: RowId) -> HotkeySetting {
    let settings = &model.screen_tools.settings;
    match id {
        RowId::PickHotkey => settings.picker.hotkey,
        RowId::MeasureHotkey => settings.ruler.hotkey,
        _ => super::snap_rows::hotkey_of(model, id).unwrap_or(HotkeySetting::Off),
    }
}

/// The hotkey `id` records.
pub(super) fn hotkey_target(id: RowId) -> Option<HotkeyTarget> {
    match id {
        RowId::PickHotkey => Some(HotkeyTarget::Pick),
        RowId::MeasureHotkey => Some(HotkeyTarget::Measure),
        RowId::SnapHotkey => Some(HotkeyTarget::Snap),
        _ => None,
    }
}

impl SettingsView {
    /// What activating a control of this page does: a change to a tool's own
    /// file, named for its history. `None` for a target of another page.
    pub(super) fn screen_tools_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let (row, change) = match target {
            Target::History(history) => return Some(self.history_activate(history)),
            Target::Segment(RowId::Countdown, 4) => return Some(self.open_countdown_field()),
            Target::Segment(row, index) if is_screen_tools_row(row) => (row, self.choice_change(row, index)),
            Target::Toggle(row) if is_screen_tools_row(row) => (row, self.toggle_change(row)),
            Target::Button(RowId::PrintScreenWindows) => {
                return Some(SettingsOutcome::action(SettingsAction::OpenWindowsPage("ms-settings:easeofaccess-keyboard")));
            }
            Target::Button(RowId::SaveFolder) => {
                return Some(SettingsOutcome::action(SettingsAction::PickSnapFolder { recordings: false }));
            }
            Target::Button(RowId::RecordFolder) => {
                return Some(SettingsOutcome::action(SettingsAction::PickSnapFolder { recordings: true }));
            }
            Target::Button(RowId::ManageHistory) => return Some(SettingsOutcome::action(SettingsAction::OpenModulesHistory)),
            _ => return None,
        };
        Some(match change {
            Some((label, operation)) => SettingsOutcome::action(SettingsAction::ScreenTool {
                label,
                operation,
                coalesce: Some(StepRow(row)),
            }),
            None => SettingsOutcome::redraw(true),
        })
    }

    /// The change choosing option `index` of `row` makes; `None` when it is
    /// the option chosen already.
    pub(super) fn choice_change(&self, row: RowId, index: usize) -> Option<(Phrase, crate::config::StoreOperation)> {
        if chosen(&self.model, row) == Some(index) {
            return None;
        }
        let spec = spec_of(row)?;
        let Control::Segmented(labels) = spec.control else {
            return None;
        };
        let operation = match row {
            RowId::CopyFormat => HexpickKey::CopyFormat.operation(FORMATS.get(index)?.token()),
            RowId::RulerUnit => HexpickKey::RulerUnit.operation(UNITS.get(index)?.token()),
            _ => return self.snap_choice_change(row, index),
        };
        Some((choice_step(spec.step?).with_copy("choice", *labels.get(index)?), operation))
    }

    /// The change flipping `row`'s switch makes.
    fn toggle_change(&self, row: RowId) -> Option<(Phrase, crate::config::StoreOperation)> {
        let on = !toggled(&self.model, row);
        let spec = spec_of(row)?;
        let operation = match row {
            RowId::SnapToEdges => HexpickKey::Snap.operation(if on { "true" } else { "false" }),
            _ => return self.snap_toggle_change(row),
        };
        let step = if on { copy::STEP_ON } else { copy::STEP_OFF };
        Some((Phrase::new(step).with_copy("setting", spec.step?), operation))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SCREEN_TOOLS, is_screen_tools_row};
    use crate::config::{BarStyle, CopyFormat, HotkeySetting, RulerUnit, StoreOperation};
    use crate::locale::Catalog;
    use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::{RowId, page_rows};
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsView, test_model};
    use std::time::Instant;

    fn view() -> SettingsView {
        SettingsView::new(test_model::model(), BarStyle::Premium, Catalog::english())
    }

    fn operation(action: SettingsAction) -> (String, StoreOperation) {
        match action {
            SettingsAction::ScreenTool { label, operation, .. } => (label.render(Catalog::english()), operation),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_page_holds_the_rows_of_the_three_tools_after_keyboard_and_none_writes_hexways_file() {
        assert_eq!(page_rows(Page::ScreenTools), SCREEN_TOOLS);
        assert_eq!(SCREEN_TOOLS.len(), 23);
        assert!(SCREEN_TOOLS.iter().all(|spec| spec.key.is_none()), "no key of Hexway's own");
        assert!(Page::ScreenTools.keys().is_empty(), "no reset of the page takes a Hexway key");
        let keyboard = Page::ALL.iter().position(|page| *page == Page::Keyboard).unwrap();
        assert_eq!(Page::ALL[keyboard + 1], Page::ScreenTools);
        assert!(is_screen_tools_row(RowId::SnapToEdges) && !is_screen_tools_row(RowId::StartHotkey));
        assert!(is_screen_tools_row(RowId::SnapHotkey) && is_screen_tools_row(RowId::Countdown));
    }

    #[test]
    fn a_choice_makes_a_change_to_hexpicks_key_and_the_option_chosen_already_makes_none() {
        let mut view = view();
        let now = Instant::now();
        let (words, set) = operation(view.activate(Target::Segment(RowId::CopyFormat, 1), now).action);
        assert_eq!(words, "Copy format to RGB");
        assert_eq!(set, crate::config::HexpickKey::CopyFormat.operation("rgb"));
        let (_, unit) = operation(view.activate(Target::Segment(RowId::RulerUnit, 1), now).action);
        assert_eq!(unit, crate::config::HexpickKey::RulerUnit.operation("dip"));
        let same = view.activate(Target::Segment(RowId::CopyFormat, 0), now);
        assert_eq!(same.action, SettingsAction::None, "HEX is chosen already");
    }

    #[test]
    fn the_switch_flips_snapping_and_the_page_reads_the_model_it_is_given() {
        let mut model = test_model::model();
        model.screen_tools.settings.ruler.snap = false;
        model.screen_tools.settings.picker.copy_format = CopyFormat::Hsl;
        model.screen_tools.settings.ruler.unit = RulerUnit::Dip;
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let (words, snap) = operation(view.activate(Target::Toggle(RowId::SnapToEdges), Instant::now()).action);
        assert_eq!(words, "Snap to edges on");
        assert_eq!(snap, crate::config::HexpickKey::Snap.operation("true"));
        assert_eq!(view.chosen(RowId::CopyFormat), Some(2));
        assert_eq!(view.chosen(RowId::RulerUnit), Some(1));
    }

    #[test]
    fn after_a_capture_opens_the_editor_by_default_and_writes_hexsnap_s_after_key_in_both_languages() {
        use crate::config::{CaptureAfter, HexsnapKey};
        use crate::ui::settings::rows::{Control, spec_of};
        use crate::ui::settings::screen_text::option_names;
        let now = Instant::now();
        let mut view = view();
        assert_eq!(view.chosen(RowId::AfterCapture), Some(0), "Open the editor is the default");
        assert_eq!(view.activate(Target::Segment(RowId::AfterCapture, 0), now).action, SettingsAction::None, "chosen already");
        let (step, set) = operation(view.activate(Target::Segment(RowId::AfterCapture, 1), now).action);
        assert_eq!((step.as_str(), set), ("After a capture to Copy and save", HexsnapKey::After.operation(CaptureAfter::Chip.token())));
        let mut model = test_model::model();
        model.screen_tools.snap.settings.capture.after = CaptureAfter::Chip;
        let mut chip = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        assert_eq!(chip.chosen(RowId::AfterCapture), Some(1));
        let (_, back) = operation(chip.activate(Target::Segment(RowId::AfterCapture, 0), now).action);
        assert_eq!(back, HexsnapKey::After.operation("editor"));
        let Some(Control::Segmented(labels)) = spec_of(RowId::AfterCapture).map(|spec| spec.control) else { panic!("a choice") };
        let model = test_model::model();
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(option_names(&model, RowId::AfterCapture, labels, Catalog::english()), ["Open the editor", "Copy and save"]);
        assert_eq!(option_names(&model, RowId::AfterCapture, labels, french), ["Ouvrir l'\u{e9}diteur", "Copier et enregistrer"]);
    }

    #[test]
    fn the_hotkey_rows_record_for_the_screen_tools_and_read_their_chords() {
        let mut model = test_model::model();
        model.screen_tools.settings.picker.hotkey = HotkeySetting::Chord(crate::config::HotkeyChord::DEFAULT);
        model.screen_tools.snap.settings.capture.hotkey = HotkeySetting::Chord(crate::config::HotkeyChord::DEFAULT);
        let view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        assert_eq!(view.hotkey_target(RowId::PickHotkey), Some(HotkeyTarget::Pick));
        assert_eq!(view.hotkey_target(RowId::MeasureHotkey), Some(HotkeyTarget::Measure));
        assert_eq!(view.hotkey_target(RowId::SnapHotkey), Some(HotkeyTarget::Snap));
        assert_eq!(view.hotkey_of(RowId::PickHotkey), HotkeySetting::Chord(crate::config::HotkeyChord::DEFAULT));
        assert_eq!(view.hotkey_of(RowId::SnapHotkey), HotkeySetting::Chord(crate::config::HotkeyChord::DEFAULT));
        assert_eq!(view.hotkey_of(RowId::MeasureHotkey), HotkeySetting::Off);
    }
}
