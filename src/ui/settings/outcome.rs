//! What the settings window asks of the application: a change to commit or
//! reset, a walk of the history, a caption button, something to open, a
//! shortcut recorded, Quit. Each input gives back whether to draw and at most
//! one of these.

// -- Crate Imports --
use super::pages::Page;
use super::rows::RowId;
use crate::config::{BarEdit, DockEdge, Edit, HotkeyChord, SettingKey};
use crate::ui::copy::Phrase;

/// A caption button's command. Maximize restores a maximized window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionCommand {
    Minimize,
    Maximize,
    Close,
}

/// The row a change came from, compared and never read: a second change
/// from the same row may join the step before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepRow(pub(in crate::ui) RowId);

#[cfg(test)]
impl StepRow {
    /// Two different rows.
    pub fn two() -> (StepRow, StepRow) {
        (StepRow(RowId::Thickness), StepRow(RowId::Width))
    }
}

/// Which hotkey a row records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyTarget {
    Start,
    PutBack,
    /// A hive's, by its id.
    Hive(String),
}

/// What one input asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    None,
    /// Make a change, live, as one step; `label` names it in the history
    /// ("Bar style to Console"), and a change from the same `coalesce` row
    /// within a moment joins the step before it.
    Commit {
        label: Phrase,
        edits: Vec<Edit>,
        coalesce: Option<StepRow>,
        /// Say it on the status line with Undo: a removal.
        announce: bool,
    },
    /// Take a key out of `settings.ini`, so its default applies again.
    Reset {
        label: Phrase,
        key: SettingKey,
    },
    /// Take every key a page's rows write, as one step.
    ResetPage(Page),
    /// Take every singleton key, as one step, with a save point first.
    ResetAll,
    Undo,
    Redo,
    /// The status line's Undo: walk back the step with this serial, only
    /// while it is still the newest.
    UndoStep(u64),
    /// A caption button was clicked.
    Caption(CaptionCommand),
    OpenStart,
    EditStartLayout,
    OpenConfigFile,
    OpenPath(String),
    OpenWindowsTaskbarSettings,
    /// Quit Hexway, after its confirm.
    Quit,
    /// Recording a shortcut began, or ended with nothing recorded.
    CaptureStarted,
    CaptureEnded,
    /// A shortcut was recorded for `target`; the application checks who else
    /// holds it before anything changes.
    Chord {
        target: HotkeyTarget,
        chord: HotkeyChord,
    },
    /// Take the chord from whoever holds it and give it to `target`, as one
    /// step.
    TakeChord {
        target: HotkeyTarget,
        chord: HotkeyChord,
    },
    ClearHotkey(HotkeyTarget),
    /// Open Start the way its hotkey does.
    TryStartHotkey,
    /// Change the bar of the screen `device_name`, live, as one step, named
    /// and joined like `Commit`.
    ScreenEdit {
        device_name: String,
        edit: BarEdit,
        label: Phrase,
        coalesce: Option<StepRow>,
    },
    /// Put every screen's bar on `edge`, as one step.
    EdgeEverywhere(DockEdge),
    /// Forget the setup of the screen record with this id.
    ForgetScreen(String),
    /// Show each screen's number on it.
    IdentifyScreens,
    /// Keep, or revert, the change waiting to be kept.
    KeepChange,
    RevertChange,
}

/// The result of one input.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsOutcome {
    pub redraw: bool,
    pub action: SettingsAction,
}

impl SettingsOutcome {
    pub(in crate::ui) fn unchanged() -> SettingsOutcome {
        SettingsOutcome {
            redraw: false,
            action: SettingsAction::None,
        }
    }

    pub(in crate::ui) fn redraw(redraw: bool) -> SettingsOutcome {
        SettingsOutcome {
            redraw,
            action: SettingsAction::None,
        }
    }

    pub(in crate::ui) fn action(action: SettingsAction) -> SettingsOutcome {
        SettingsOutcome {
            redraw: true,
            action,
        }
    }
}
