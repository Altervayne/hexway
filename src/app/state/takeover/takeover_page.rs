//! The Windows taskbar page's side of the takeover: what must be on the main
//! bar first, put there by "Add them", and what the page is told.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{KeySwitch, TakeoverPhase};
use crate::config::{BarEdit, BarModule};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{TaskbarFacts, TaskbarState};

/// What the main bar must show before the taskbar is replaced: what the
/// status net then keeps, and Start.
const CHECKLIST: [BarModule; 5] =
    [BarModule::StartButton, BarModule::Tray, BarModule::QuickSettings, BarModule::Clock, BarModule::Bell];

impl AppState {
    /// Put what the checklist asks for on the main bar, one change each.
    pub(super) fn add_checklist_modules(&mut self) {
        let Some(main) = self.settings.effective.screen_bars.iter().find(|bar| bar.is_main) else {
            return;
        };
        let missing: Vec<BarModule> = CHECKLIST.into_iter().filter(|module| !main.lineup.contains(*module)).collect();
        let Some(device) = self.bars.iter().find(|bar| bar.spec.is_main).map(|bar| bar.monitor_device_name.clone()) else {
            return;
        };
        for module in missing {
            let name = match module {
                BarModule::StartButton => copy::MODULE_START_BUTTON.label,
                BarModule::Tray => copy::MODULE_TRAY.label,
                BarModule::QuickSettings => copy::MODULE_QUICK_SETTINGS.label,
                BarModule::Bell => copy::MODULE_BELL.label,
                _ => copy::MODULE_CLOCK.label,
            };
            let label = Phrase::new(copy::STEP_MODULE_SHOWN).with_copy("module", name.unwrap_or(copy::PAGE_TASKBAR));
            self.commit_screen_edit(&device, BarEdit::Module(module, true), label, None);
        }
    }

    /// What the Windows taskbar page shows.
    pub(in crate::app::state) fn taskbar_facts(&self) -> TaskbarFacts {
        let side = &self.takeover;
        let state = match side.phase {
            TakeoverPhase::Beside if side.flow_open => TaskbarState::Flow,
            TakeoverPhase::Beside => TaskbarState::Beside,
            TakeoverPhase::Trial { until, updated } => TaskbarState::Trial {
                seconds: until.saturating_sub(side.clock()).as_secs_f32().ceil() as u32,
                updated,
            },
            TakeoverPhase::Kept => TaskbarState::Kept,
        };
        let main = self.settings.effective.screen_bars.iter().find(|bar| bar.is_main);
        TaskbarFacts {
            state,
            locked: self.settings.config_file.shell_lock.replace.as_ref().map(|line| line.text()),
            unavailable: side.record.is_none() || side.installation.is_none(),
            unclean: side.unclean,
            checklist_met: main.is_some_and(|bar| bar.enabled && CHECKLIST.iter().all(|module| bar.lineup.contains(*module))),
            win_key: self.win_key_switch(KeySwitch::WinKey),
            shortcuts: self.win_key_switch(KeySwitch::Shortcuts),
            keys_unsaved: self.win_keys_unsaved(),
            win_key_refused: side.keys_refused == Some(KeySwitch::WinKey),
            shortcuts_refused: side.keys_refused == Some(KeySwitch::Shortcuts),
        }
    }
}
