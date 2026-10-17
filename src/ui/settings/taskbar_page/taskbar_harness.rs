//! The Windows key switches driven as a person drives them, for tests outside
//! the settings window: a click on the switch, the same on both pages and in
//! every phase, through the same activation a click or Space takes, and
//! whether that switch draws on.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::rows::RowId;
use super::super::target::Target;
use super::super::test_model::model;
use super::TaskbarFacts;
use crate::config::BarStyle;
use crate::locale::Catalog;

impl SettingsView {
    /// The window over a fresh Hexway's model, the page showing `facts`.
    pub(crate) fn with_taskbar_facts(facts: TaskbarFacts) -> SettingsView {
        SettingsView::new(SettingsModel { taskbar: facts, ..model() }, BarStyle::Premium, Catalog::english())
    }

    /// The page shows `facts` now.
    pub(crate) fn show_taskbar_facts(&mut self, facts: TaskbarFacts) {
        let model = SettingsModel { taskbar: facts, ..self.model.clone() };
        self.set_model(model);
    }

    /// A click on the Windows key switch (`shortcuts` for the shortcuts').
    pub(crate) fn click_win_key_switch(&mut self, shortcuts: bool) -> SettingsOutcome {
        self.activate(Target::Toggle(self.win_key_row(shortcuts)), Instant::now())
    }

    /// Whether that switch answers a click on the Windows taskbar page.
    pub(crate) fn win_key_switch_live(&mut self, shortcuts: bool) -> bool {
        self.go_to(super::super::pages::Page::Taskbar);
        self.relayout_with(&|text, _| text.len() as f32 * 7.0);
        self.layout.row(self.win_key_row(shortcuts)).is_some_and(|row| !row.text.disabled())
    }

    /// Whether that switch draws on.
    pub(crate) fn win_key_switch_on(&self, shortcuts: bool) -> bool {
        self.toggled(self.win_key_row(shortcuts))
    }

    fn win_key_row(&self, shortcuts: bool) -> RowId {
        match shortcuts {
            false => RowId::WinKeyStart,
            true => RowId::WinKeyShortcuts,
        }
    }
}
