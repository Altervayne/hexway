//! The side modules' own files as the settings window edits them, one side
//! per file: Hexpick's `settings.ini` (the picker's rows, the favourites),
//! Hexspan's (the ruler's rows) and Hexsnap's (the capture and recording
//! rows) and Hexboard's (the clipboard history's keys and exclusions), each
//! with its live store, a writer and a history of steps of its own, and Hexpick's pick history, which the colour
//! history window lists and clears. Hexway's own `settings.ini` and its
//! history are never touched from here, and no key of a side file enters
//! them: one step touches one file, and Undo takes the newest step of any.
//! The settings app's part (`side_commit`) holds what a commit does to the
//! files; the app's part (`commits`) says it and follows it.

// Submodules.
mod book;
mod commits;
mod holders;
mod order;
mod outcomes;
mod side_commit;
#[cfg(test)]
mod side_commit_tests;
mod sides;
mod snap_settings;
mod walk;

pub(in crate::app::state) use holders::file_of;
pub(in crate::app::state) use order::{SettingsFile, UndoOrder};

// -- Std Imports --
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Instant;

// -- Crate Imports --
use super::settings_window::LastStep;
use crate::app::hexpick_writer::HexpickWriter;
use crate::app::quit_bound::StopBudget;
use crate::app::request_worker::{OutcomeQueue, outcome_queue, take_outcomes};
use crate::app::takeover::unix_now;
use crate::app::settings_writer::WriterCommand;
use crate::config::{
    ColourBook, Exclusion, HexColour, HexboardSettings, HexpickSave, HexpickSession, HexpickSettings, HexsnapSettings,
    HexpickDisk, History, Palette, RulerCopy, SaveSnapshot, SettingsPaths, SideFile, hexpick_history_path, load_side_settings,
    read_settings_bytes,
};
use crate::ui::copy::Phrase;

/// Whether a side file holds a change made to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum SideSaved {
    Saved,
    /// The writer has not answered yet.
    OnItsWay,
    /// Nothing is to be written: the change holds until Hexway ends.
    Unsaved,
}

/// What the settings app keeps for one side module's files.
pub(in crate::app::state) struct HexpickSide {
    /// Whose file it is.
    pub(in crate::app::state) file: SideFile,
    /// The live store, read at startup and held for the run.
    session: Option<HexpickSession>,
    paths: Option<SettingsPaths>,
    /// The ruler's copy into this file failed as the app started, and has
    /// not landed since: tried again before the file is written.
    copy_owed: Option<RulerCopy>,
    /// Steps of this file, apart from the other files', and, on Hexpick's
    /// side, the order every step of every file was made in.
    pub(in crate::app::state) history: History<Phrase>,
    pub(in crate::app::state) last_step: Option<LastStep>,
    pub(in crate::app::state) order: UndoOrder,
    /// What the writer's saves did, apart from Hexway's own.
    outcomes: OutcomeQueue<HexpickSave>,
    writer: Option<HexpickWriter>,
    /// The pick history as the colour history window lists it, read from its
    /// file once, kept in step with every pick and clear after, and read
    /// again when the window opens and the file changed.
    pub(in crate::app::state) colours: ColourBook,
}

impl HexpickSide {
    /// The side of `file`, nothing read yet.
    pub(in crate::app::state) fn new(file: SideFile) -> HexpickSide {
        HexpickSide {
            file,
            session: None,
            paths: None,
            copy_owed: None,
            history: History::new(),
            last_step: None,
            order: UndoOrder::default(),
            outcomes: outcome_queue(),
            writer: None,
            colours: ColourBook::default(),
        }
    }

    /// Read the file's `settings.ini` at `paths` once, writing nothing.
    pub(in crate::app::state) fn load_from(&mut self, paths: Option<SettingsPaths>) {
        let (store, baseline) = load_side_settings(self.file, paths.as_ref());
        self.session = Some(HexpickSession::new(store, baseline));
        self.paths = paths;
    }

    /// Take in the file as it is on the disk now. `None` when it cannot be
    /// read, or never was.
    pub(in crate::app::state) fn read_again(&mut self) -> Option<HexpickDisk> {
        let bytes = read_settings_bytes(&self.paths.as_ref()?.settings_file).ok()?;
        Some(self.session.as_mut()?.changed_on_disk(bytes))
    }

    /// Whether the file made sense when it was last read.
    pub(in crate::app::state) fn makes_sense(&self) -> bool {
        self.session.as_ref().is_some_and(|session| !session.is_unreadable())
    }

    /// Whether nothing is saved to the file because the line that names its
    /// module is gone from it.
    pub(in crate::app::state) fn lost_header(&self) -> bool {
        self.session.as_ref().is_some_and(HexpickSession::lost_header)
    }

    /// Hand `snapshot` to the file's writer, started with the first one, which
    /// announces each save through `notify`. Returns the writer's sender when
    /// this started it, for the session's end.
    pub(in crate::app::state) fn hand_to_writer(
        &mut self,
        snapshot: SaveSnapshot,
        notify: impl Fn() + Send + 'static,
    ) -> Option<Sender<WriterCommand>> {
        let mut started = None;
        if self.writer.is_none() {
            let Some(paths) = self.paths.clone().filter(|paths| paths.backup_directory.is_some()) else {
                eprintln!("hexway: {} has nowhere to be saved", self.file.reported);
                return None;
            };
            match HexpickWriter::spawn(self.file, paths, self.outcome_queue(), notify) {
                Ok(writer) => {
                    started = Some(writer.command_sender());
                    self.writer = Some(writer);
                }
                Err(error) => {
                    eprintln!("hexway: {error}");
                    return None;
                }
            }
        }
        if let Some(writer) = &self.writer {
            writer.save(snapshot);
        }
        started
    }

    /// Its writer ended: count what it saved last as saved.
    pub(in crate::app::state) fn take_last_saves(&mut self) {
        for outcome in take_outcomes(&self.outcomes) {
            if let (HexpickSave::Saved { revision, bytes }, Some(session)) = (outcome, &mut self.session) {
                session.saved(revision, bytes);
            }
        }
    }

    /// How the file stands to the last change of `subject`, a setting's key or
    /// a record. `given_up` is the newest save its writer just gave up.
    pub(in crate::app::state) fn saved(&self, subject: &str, given_up: Option<u64>) -> SideSaved {
        let Some(session) = &self.session else {
            return SideSaved::Unsaved;
        };
        match session.unsaved_revision(subject) {
            None => SideSaved::Saved,
            Some(revision) if self.writer.is_some() && session.awaits_writer(revision, given_up) => SideSaved::OnItsWay,
            Some(_) => SideSaved::Unsaved,
        }
    }

    /// Every setting of the file, the defaults before it is read.
    pub(in crate::app::state) fn settings(&self) -> HexpickSettings {
        self.session.as_ref().map(|session| *session.settings()).unwrap_or_default()
    }

    /// Hexsnap's settings; the defaults before they are read, and for any
    /// other file.
    pub(in crate::app::state) fn snap_settings(&self) -> HexsnapSettings {
        self.session.as_ref().map(|session| session.snap_settings().clone()).unwrap_or_default()
    }

    /// Hexboard's settings; the defaults before they are read, and for any
    /// other file.
    pub(in crate::app::state) fn board_settings(&self) -> HexboardSettings {
        self.session.as_ref().map(|session| *session.board_settings()).unwrap_or_default()
    }

    /// Win+V's switch as Hexboard's file has it; `None` while it does not.
    pub(in crate::app::state) fn win_v_chosen(&self) -> Option<bool> {
        self.session.as_ref().and_then(HexpickSession::win_v_chosen)
    }

    /// The apps Hexboard's file never keeps.
    pub(in crate::app::state) fn exclusions(&self) -> &[Exclusion] {
        self.session.as_ref().map(HexpickSession::exclusions).unwrap_or_default()
    }

    /// The favourites' palettes, in order.
    pub(in crate::app::state) fn palettes(&self) -> &[Palette] {
        self.session.as_ref().map(HexpickSession::palettes).unwrap_or_default()
    }

    /// The colours starred, in order.
    pub(in crate::app::state) fn favourites(&self) -> Vec<HexColour> {
        let palettes = self.palettes();
        palettes.first().map(|palette| palette.swatches.iter().map(|swatch| swatch.colour).collect()).unwrap_or_default()
    }

    /// Read the pick history from its file if it never was: the one read
    /// the app made before, now with one stat beside it. Every pick and
    /// clear calls this, and it touches no disk after the first time.
    pub(in crate::app::state) fn load_colours(&mut self) {
        let size = self.settings().picker.history_size;
        self.colours.read_once(hexpick_history_path().as_deref(), size, unix_now());
    }

    /// Read the pick history again if its file's size or write time changed
    /// since it was read: one stat, run when the colour history window
    /// opens or is asked for again, on the UI thread.
    pub(in crate::app::state) fn read_colours(&mut self) {
        let size = self.settings().picker.history_size;
        self.colours.read_if_changed(hexpick_history_path().as_deref(), size, unix_now());
    }

    /// The queue the writer reports its saves to.
    fn outcome_queue(&self) -> OutcomeQueue<HexpickSave> {
        Arc::clone(&self.outcomes)
    }

    /// Ask the file's writer, when one runs, to save what it holds and stop,
    /// without waiting.
    pub(in crate::app::state) fn signal_writer_stop(&self) {
        if let Some(writer) = &self.writer {
            writer.signal_stop();
        }
    }

    /// Wait for the file's writer against `budget`, with its floor once the
    /// deadline passed.
    pub(in crate::app::state) fn finish_writer(&mut self, budget: &mut StopBudget) {
        if let Some(writer) = &mut self.writer {
            writer.finish_by(budget.writer_deadline(Instant::now()));
        }
    }
}
