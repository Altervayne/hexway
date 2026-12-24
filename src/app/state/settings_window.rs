//! What the application keeps for the settings app: the settings window and
//! the editor window while each is open, the settings history (its own,
//! apart from Start's and the bar's, for every change made in either, and
//! alive until Hexway restarts), and the last step, which a quick second
//! change from the same row joins.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::hexpick_files::HexpickSide;
use super::settings_instance::SettingsInstance;
use crate::config::{HEXBOARD_FILE, HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, History};
use crate::ui::StepRow;
use crate::ui::copy::Phrase;

/// How soon a second change from the same row joins the step before it.
pub(super) const COALESCE_WITHIN: Duration = Duration::from_secs(1);

/// The step a change from the same row may join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LastStep {
    pub(super) row: StepRow,
    pub(super) at: Instant,
    pub(super) serial: u64,
}

/// One of the windows built from the settings window's parts: the settings
/// window, the editor window holding one record, Hexpick's colour history
/// window, the converter window, or the modules history window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Pane {
    #[default]
    Settings,
    Record,
    ColourHistory,
    Converter,
    ModulesHistory,
}

impl Pane {
    /// Every window, whether it is open or not.
    pub(super) const ALL: [Pane; 5] =
        [Pane::Settings, Pane::Record, Pane::ColourHistory, Pane::Converter, Pane::ModulesHistory];
}

/// The settings app's part of the application state.
pub(super) struct SettingsApp {
    pub(super) instance: Option<SettingsInstance>,
    /// The editor window, while it is open, and the window whose input is
    /// being handled: the one a change's line and its Undo go to.
    pub(super) record: Option<SettingsInstance>,
    /// Hexpick's colour history window, while it is open.
    pub(super) colour_window: Option<SettingsInstance>,
    /// The converter window, while it is open, and what the converter
    /// remembers for the session once it closes.
    pub(super) converter_window: Option<SettingsInstance>,
    pub(super) converter_memory: crate::ui::ConverterMemory,
    /// The converter window's tip: its timing and its window.
    pub(super) converter_tip: super::settings_windows::ConverterTipSide,
    /// The modules history window, while it is open, and its size and screen
    /// once it closes.
    pub(super) modules_window: Option<SettingsInstance>,
    pub(super) modules_memory: crate::ui::HistoryMemory,
    pub(super) acting: Pane,
    /// The editor window's title as last given.
    pub(super) record_title: String,
    /// An editor window opened since Hexway started: the first says how
    /// changes save.
    pub(super) editor_seen: bool,
    /// The Open dialog asked for by the editor window's fields, while it is
    /// up: it is modal to that window, not the settings window.
    pub(super) editor_dialog: bool,
    pub(super) history: History<Phrase>,
    pub(super) last_step: Option<LastStep>,
    /// Hexpick's file: its store, its steps, its writer.
    pub(super) hexpick: HexpickSide,
    /// Hexspan's file: the ruler's keys, its steps, its writer.
    pub(super) hexspan: HexpickSide,
    /// Hexsnap's file: the capture and recording keys, its steps, its writer.
    pub(super) hexsnap: HexpickSide,
    /// Hexboard's file: the clipboard history's keys and exclusions.
    pub(super) hexboard: HexpickSide,
    /// Get started shows: the first run has not ended, or About asked.
    pub(super) get_started: bool,
    /// The handover of `config.ini`, while its step stands.
    pub(super) handover: super::setup::HandoverState,
    /// The export under review and the import being previewed.
    pub(super) setup_files: super::setup::SetupFilesState,
    /// Start with Windows as last read, and the jobs on their way.
    pub(super) sign_in: crate::app::start_with_windows::SignInCache,
}

impl Default for SettingsApp {
    /// No window open, and each side file's side its own, nothing read yet.
    fn default() -> SettingsApp {
        SettingsApp {
            instance: None,
            record: None,
            colour_window: None,
            converter_window: None,
            converter_memory: Default::default(),
            converter_tip: Default::default(),
            modules_window: None,
            modules_memory: Default::default(),
            acting: Pane::default(),
            record_title: String::new(),
            editor_seen: false,
            editor_dialog: false,
            history: History::new(),
            last_step: None,
            hexpick: HexpickSide::new(HEXPICK_FILE),
            hexspan: HexpickSide::new(HEXSPAN_FILE),
            hexsnap: HexpickSide::new(HEXSNAP_FILE),
            hexboard: HexpickSide::new(HEXBOARD_FILE),
            get_started: false,
            handover: Default::default(),
            setup_files: Default::default(),
            sign_in: Default::default(),
        }
    }
}

impl SettingsApp {
    /// The window of `pane`, while it is open.
    pub(super) fn pane_mut(&mut self, pane: Pane) -> Option<&mut SettingsInstance> {
        match pane {
            Pane::Settings => self.instance.as_mut(),
            Pane::Record => self.record.as_mut(),
            Pane::ColourHistory => self.colour_window.as_mut(),
            Pane::Converter => self.converter_window.as_mut(),
            Pane::ModulesHistory => self.modules_window.as_mut(),
        }
    }

    pub(super) fn pane(&self, pane: Pane) -> Option<&SettingsInstance> {
        match pane {
            Pane::Settings => self.instance.as_ref(),
            Pane::Record => self.record.as_ref(),
            Pane::ColourHistory => self.colour_window.as_ref(),
            Pane::Converter => self.converter_window.as_ref(),
            Pane::ModulesHistory => self.modules_window.as_ref(),
        }
    }

    /// The window whose input is being handled, while it is open.
    pub(super) fn acting_mut(&mut self) -> Option<&mut SettingsInstance> {
        self.pane_mut(self.acting)
    }

    /// A change was made: no status line's Undo stays, which would walk back
    /// something else now.
    pub(super) fn drop_status_actions(&mut self) {
        for pane in Pane::ALL {
            if let Some(instance) = self.pane_mut(pane) {
                if instance.view.drop_status_action() {
                    instance.handle.invalidate_all();
                }
            }
        }
    }

    /// The window recording a shortcut, while one does.
    pub(super) fn capturing_pane(&self) -> Option<Pane> {
        Pane::ALL
            .into_iter()
            .find(|pane| self.pane(*pane).is_some_and(|instance| instance.view.capturing()))
    }

    /// Which of the two windows `window` is.
    pub(super) fn pane_of(&self, window: crate::platform::WindowHandle) -> Option<Pane> {
        Pane::ALL
            .into_iter()
            .find(|pane| self.pane(*pane).is_some_and(|instance| instance.handle == window))
    }
}

/// The serial of the step a change from `row` at `now` joins, if any: the
/// last step, while it is still the history's `newest`, so a change never
/// goes unrecorded into a step that can no longer take it.
pub(super) fn joins(
    last: Option<&LastStep>,
    row: StepRow,
    now: Instant,
    newest: Option<u64>,
) -> Option<u64> {
    let last = last?;
    let joins = last.row == row
        && now.duration_since(last.at) < COALESCE_WITHIN
        && newest == Some(last.serial);
    joins.then_some(last.serial)
}

/// The Undo a commit's status line offers: the step it recorded, when it
/// asks to be announced. A refused change, one too large to undo, or one
/// that changed nothing offers none, so no line says "Done" with an Undo
/// that would walk back something else.
pub(super) fn offered_undo(recorded: Option<u64>, announce: bool) -> Option<u64> {
    recorded.filter(|_| announce)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COALESCE_WITHIN, LastStep, joins, offered_undo};
    use crate::ui::StepRow;
    use std::time::Instant;

    #[test]
    fn a_change_from_the_same_row_within_a_moment_joins_the_step_before() {
        let now = Instant::now();
        let (thickness, width) = StepRow::two();
        let last = LastStep {
            row: thickness,
            at: now,
            serial: 7,
        };
        let newest = Some(7);
        assert_eq!(joins(Some(&last), thickness, now, newest), Some(7));
        assert_eq!(joins(Some(&last), width, now, newest), None);
        assert_eq!(
            joins(Some(&last), thickness, now + COALESCE_WITHIN, newest),
            None
        );
        assert_eq!(joins(None, thickness, now, newest), None);
    }

    #[test]
    fn only_a_recorded_announced_step_offers_an_undo() {
        assert_eq!(offered_undo(Some(3), true), Some(3));
        assert_eq!(offered_undo(Some(3), false), None);
        assert_eq!(offered_undo(None, true), None, "refused or changed nothing");
    }

    #[test]
    fn a_change_never_joins_a_step_that_is_no_longer_the_newest() {
        let now = Instant::now();
        let (thickness, _) = StepRow::two();
        let last = LastStep {
            row: thickness,
            at: now,
            serial: 7,
        };
        assert_eq!(joins(Some(&last), thickness, now, Some(8)), None);
        assert_eq!(joins(Some(&last), thickness, now, None), None);
    }
}
