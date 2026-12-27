//! What the settings window asks of the application: a change to commit or
//! reset, a walk of the history, a caption button, something to open, Quit.
//! Each input gives back whether to draw and at most one of these.

// -- Crate Imports --
pub use super::hotkey_target::HotkeyTarget;
use super::pages::Page;
use super::rows::RowId;
use crate::config::{BarEdit, DockEdge, Edit, HexColour, HotkeyChord, SettingKey, StoreOperation};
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

/// An answer to a run from its routine's editor: Retry and Skip while it is
/// paused, Stop at any time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunAnswer {
    Retry,
    Skip,
    Stop,
}

/// What the colour history window asks of the application, which owns the
/// clipboard, the history and the favourites.
#[derive(Clone, Debug, PartialEq)]
pub enum ColourAction {
    /// Open the picker over the frozen screens.
    Pick,
    /// Put `text`, a format of `colour`, on the clipboard.
    Copy { text: String, colour: HexColour },
    /// Star `colour`, or take its star away.
    Star(HexColour),
    /// Empty the pick history; the favourites stay.
    ClearHistory,
    /// Keep the window above the others, or not.
    KeepOnTop(bool),
}

/// What one input asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    None,
    /// An action of the colour history window, and of the converter window.
    Colour(ColourAction),
    Converter(super::converter_mode::ConverterAction),
    /// What the modules history window asks, by a row's key.
    ModulesHistory(crate::ui::module_history::HistoryAction),
    Update(crate::ui::update::UpdateAct),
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
    /// Make a change to Hexpick's file, live, as one step of its history;
    /// named and joined like `Commit`.
    ScreenTool {
        label: Phrase,
        operation: StoreOperation,
        coalesce: Option<StepRow>,
    },
    /// Pick the folder Hexsnap saves captures into, or, for `recordings`,
    /// recordings.
    PickSnapFolder {
        recordings: bool,
    },
    /// Take a key out of `settings.ini`, so its default applies again.
    Reset {
        label: Phrase,
        key: SettingKey,
    },
    /// Take several keys out, as one step: a world clock's zone and name.
    ResetKeys {
        label: Phrase,
        keys: Vec<SettingKey>,
    },
    /// Pick a calendar file for the slot at this place, from 0.
    PickCalendarFile(u8),
    /// Put the tray icon `id` on the bar, or among the hidden icons.
    MoveTrayIcon { id: u64, to_bar: bool },
    /// Give the tray icon `id` back its default place: its record goes.
    TrayUseDefault(u64),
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
    /// Open Start on the picker for the picture its footer shows.
    OpenAccountPicker,
    /// Start the installed program's uninstaller; nothing else.
    OpenUninstaller,
    OpenConfigFile,
    OpenPath(String),
    /// Open this file in Notepad, whatever its name ends with.
    OpenTextFile(String),
    /// Open the modules history window.
    OpenModulesHistory,
    /// The modules' list in the rail was opened or closed, to be kept.
    KeepModulesList { closed: bool },
    /// Open the page of Windows' settings, or of the web, this URI names.
    OpenWindowsPage(&'static str),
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
    /// Pick an app, file or folder and put a quick command opening it in
    /// the side panel's first icon row, as one step.
    AddPathToBand(crate::ui::start::PathKind),
    /// A change from the routine and quick command editors, as one step,
    /// named and joined like `Commit`; a record it makes opens in the editor,
    /// lands as a tile on `pin_page` when Start asked for it, at the side
    /// panel's end when its "+ Add" did (`to_side`), and becomes the quick
    /// command Terminal opens when made `for_terminal`.
    Record {
        edit: crate::config::RecordEdit,
        label: Phrase,
        coalesce: Option<StepRow>,
        announce: bool,
        pin_page: Option<usize>,
        to_side: bool,
        for_terminal: bool,
    },
    /// Place the step written as `step` in `zone` on the connected screen at
    /// `screen`, the main one when `None`: one record edit, named and joined
    /// like `Record`.
    PlaceStep {
        step: String,
        zone: String,
        screen: Option<usize>,
        label: Phrase,
        coalesce: Option<StepRow>,
    },
    /// Run the routine or command written as this section, as it is saved.
    TestRecord(String),
    /// Open the editor window on a record, or bring it forward on it.
    OpenRecord(super::editor::RecordRequest),
    /// Close the editor window: Done, or Close once its record went.
    CloseRecord,
    /// Write a new routine named `name`, as one step, landing as a tile on
    /// `pin_page` when Start asked for it, at the side panel's end when its
    /// "+ Add" did (`to_side`); then its first step, as another, when it is
    /// made with one.
    WriteRoutine {
        name: String,
        first_step: Option<Vec<(String, String)>>,
        pin_page: Option<usize>,
        to_side: bool,
    },
    /// An answer to the run of the routine the editor window holds.
    RunAnswer(RunAnswer),
    /// Pick a path of `kind` for the editors' field of `row`.
    Browse {
        row: StepRow,
        kind: crate::ui::start::PathKind,
    },
    /// Give Start one empty page, so its first tiles no longer show.
    StartEmpty,
    /// Start Hexway with Windows, or stop.
    StartWithWindows(bool),
    /// End Get started; show it again.
    FinishGetStarted,
    ShowGetStarted,
    /// Hand `config.ini` over, after its confirm.
    Handover,
    /// Review an export, then write it to a file the person picks; preview
    /// an import from a file the person picks.
    ExportSetup,
    ImportSetup,
    /// Take or leave the export's part at this place in its list.
    ExportPart(usize),
    SaveExport,
    CancelExport,
    /// The import's Start pages replace the person's (`true`) or follow them.
    ImportPagesReplace(bool),
    ConfirmImport,
    CancelImport,
    /// Move the pictures nothing uses aside; put the removed ones back.
    RemoveUnusedPictures,
    RestorePictures,
    /// Pick a picture for the Start button.
    PickStartButtonPicture,
    /// Draw every surface with this seed while a slider is held; `None`
    /// puts back the colours as they are.
    PreviewSeed(Option<super::colours::SeedDraft>),
    /// Save the look as a new preset; name, delete the preset with this id;
    /// take the accent, surfaces and text back to Corridor. Each one step.
    SavePreset,
    RenamePreset {
        id: String,
        name: String,
    },
    DeletePreset(String),
    ResetColours,
    /// A hive editor change, as one step of the bar's history.
    Hive(super::editor::HiveAction),
    /// What the Windows taskbar page asks for.
    Taskbar(super::taskbar_page::TaskbarAction),
    /// What Hexboard's page asks for.
    Board(super::module_rows::BoardAction),
    /// What the Quick ring page asks for.
    Ring(super::ring_page::RingAction),
    /// Put this text on the clipboard: a field's Copy or Cut.
    CopyText(String),
    /// Read the clipboard into the field being typed in.
    Paste,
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
