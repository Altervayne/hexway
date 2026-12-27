//! The rows of the Modules page and of each module's own page: Hexpick's
//! (`hexpick_rows`), Hexsnap's (`snap_rows`), Hexspan's (`hexspan_rows`) and
//! Hexboard's (`board_rows`).
//! Ordinary rows on the settings frame whose keys live in each module's own
//! file: a choice here makes a change to that file through its key table and
//! never a key of Hexway's `settings.ini`, and its Undo walks the history of
//! that file alone.

// Submodules.
mod board_facts;
mod board_rows;
#[cfg(test)]
mod board_rows_tests;
mod hexpick_rows;
mod hexspan_rows;

pub(in crate::ui) use board_facts::BoardRow;
pub use board_facts::{BoardAction, BoardFacts};
pub(super) use board_rows::{HEXBOARD, line_count, lines};
pub(super) use hexpick_rows::HEXPICK;
pub(super) use hexspan_rows::HEXSPAN;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::{HotkeyTarget, SettingsAction, SettingsOutcome, StepRow};
use super::pages::Page;
use super::row_rule::Reason;
use super::rows::{Control, RowId, RowSpec, row, spec_of};
use super::snap_rows::HEXSNAP;
use super::target::Target;
use super::values::choice_step;
use crate::config::{HexboardKey, HexpickKey, HotkeySetting, Module};
use crate::locale::Catalog;
use crate::ui::copy::Phrase;

/// The Modules page's cards, and its row for the history of every module.
pub(super) const MODULES: &[RowSpec] = &[
    row(RowId::ModuleCards, copy::MODULE_CARDS, None, Control::ModuleCards),
    row(RowId::ManageHistory, copy::CLEAR_HISTORY, None, Control::Button(copy::MANAGE_HISTORY_BUTTON)),
];

/// Hexboard's row that the Windows taskbar page has too.
const WIN_V: RowId = RowId::Board(BoardRow::WinV);

/// Whether `id` is a row whose key is in a module's own file.
fn is_module_row(id: RowId) -> bool {
    [MODULES, HEXPICK, HEXSNAP, HEXSPAN, HEXBOARD].into_iter().flatten().any(|spec| spec.id == id)
}

/// The option chosen in `id`'s segmented control.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    match id {
        RowId::CopyFormat => hexpick_rows::chosen_format(model),
        RowId::RulerUnit => hexspan_rows::chosen_unit(model),
        RowId::Board(row) => board_rows::chosen(model, row),
        _ => super::snap_rows::chosen(model, id),
    }
}

/// Whether `id`'s switch is on.
pub(super) fn toggled(model: &SettingsModel, id: RowId) -> bool {
    match id {
        RowId::SnapToEdges => model.screen_tools.settings.ruler.snap,
        WIN_V => model.screen_tools.board.settings.win_v,
        RowId::Board(row) => board_rows::toggled(model, row),
        _ => super::snap_rows::toggled(model, id),
    }
}

/// The shortcut `id` holds.
pub(super) fn hotkey_of(model: &SettingsModel, id: RowId) -> HotkeySetting {
    let settings = &model.screen_tools.settings;
    match id {
        RowId::PickHotkey => settings.picker.hotkey,
        RowId::MeasureHotkey => settings.ruler.hotkey,
        RowId::Board(BoardRow::Hotkey) => model.screen_tools.board.settings.hotkey,
        _ => super::snap_rows::hotkey_of(model, id).unwrap_or(HotkeySetting::Off),
    }
}

/// The hotkey `id` records.
pub(super) fn hotkey_target(id: RowId) -> Option<HotkeyTarget> {
    match id {
        RowId::PickHotkey => Some(HotkeyTarget::Pick),
        RowId::MeasureHotkey => Some(HotkeyTarget::Measure),
        RowId::SnapHotkey => Some(HotkeyTarget::Snap),
        RowId::Board(BoardRow::Hotkey) => Some(HotkeyTarget::Clipboard),
        _ => None,
    }
}

/// Whether `id` shows, of the rows that follow what Windows or the program
/// is.
pub(super) fn shown(model: &SettingsModel, id: RowId) -> bool {
    match id {
        WIN_V => model.modules.added.has(Module::Hexboard),
        RowId::Board(row) => board_rows::shown(model, row),
        _ => super::snap_rows::shown(model, id),
    }
}

/// The row that reveals `id` while it is hidden in place.
pub(super) fn revealed_by(model: &SettingsModel, id: RowId) -> Option<RowId> {
    match id {
        RowId::Board(row) => board_rows::revealed_by(model, row),
        _ => None,
    }
}

/// Why `id` waits on `page`.
pub(super) fn reason(model: &SettingsModel, page: Page, id: RowId) -> Option<Reason> {
    match id {
        WIN_V => super::taskbar_page::win_v_waits(model, page),
        RowId::Board(row) => board_rows::reason(model, row),
        _ => super::snap_rows::reason(model, id),
    }
}

/// The help of a row whose words follow what the module holds.
pub(super) fn help(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    match id {
        RowId::Board(row) => board_rows::help(model, row, catalog),
        _ => super::snap_rows::help(model, id, catalog),
    }
}

impl SettingsView {
    /// What activating a control of these pages does: a change to a module's
    /// own file, named for its history. `None` for a target of another page.
    pub(super) fn module_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        if let Some(outcome) = self.board_activate(target) {
            return Some(outcome);
        }
        let (row, change) = match target {
            Target::ModuleButton(module) => return Some(self.module_button(module)),
            Target::History(history) => return Some(self.history_activate(history)),
            Target::Segment(RowId::Countdown, 4) => return Some(self.open_countdown_field()),
            Target::Segment(row, index) if is_module_row(row) => (row, self.choice_change(row, index)),
            Target::Toggle(row) if is_module_row(row) => (row, self.toggle_change(row)),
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
            RowId::CopyFormat => hexpick_rows::format_operation(index)?,
            RowId::RulerUnit => hexspan_rows::unit_operation(index)?,
            RowId::Board(row) => board_rows::choice_operation(row, index)?,
            _ => return self.snap_choice_change(row, index),
        };
        Some((choice_step(spec.step?).with_copy("choice", *labels.get(index)?), operation))
    }

    /// The change flipping `row`'s switch makes.
    fn toggle_change(&self, row: RowId) -> Option<(Phrase, crate::config::StoreOperation)> {
        let on = !toggled(&self.model, row);
        let spec = spec_of(row)?;
        let written = if on { "true" } else { "false" };
        let operation = match row {
            RowId::SnapToEdges => HexpickKey::Snap.operation(written),
            WIN_V => HexboardKey::WinV.operation(written),
            RowId::Board(row) => board_rows::switch_key(row)?.operation(written),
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
    use super::{HEXBOARD, HEXPICK, HEXSNAP, HEXSPAN, MODULES, is_module_row};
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
    fn each_module_s_rows_are_on_its_own_page_after_modules_none_twice_and_none_writes_hexways_file() {
        const PAGES: [Page; 5] = [Page::Modules, Page::Hexpick, Page::Hexsnap, Page::Hexspan, Page::Hexboard];
        let rows = [MODULES, HEXPICK, HEXSNAP, HEXSPAN, HEXBOARD];
        assert_eq!(PAGES.map(page_rows), rows);
        assert_eq!(rows.map(<[_]>::len), [2, 2, 17, 3, 19], "each on one page");
        let ids: Vec<RowId> = rows.into_iter().flatten().map(|spec| spec.id).collect();
        for (index, id) in ids.iter().enumerate() {
            assert!(!ids[..index].contains(id), "{id:?} once");
            assert!(is_module_row(*id));
        }
        assert!(!is_module_row(RowId::StartHotkey));
        assert!(rows.into_iter().flatten().all(|spec| spec.key.is_none()), "no key of Hexway's own");
        assert!(PAGES.iter().all(|page| page.keys().is_empty()), "no reset of a page takes a Hexway key");
        let keyboard = Page::ALL.iter().position(|page| *page == Page::Keyboard).unwrap();
        assert_eq!(Page::ALL[keyboard + 1..keyboard + 6], PAGES, "in Setup's order, after Keyboard");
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
