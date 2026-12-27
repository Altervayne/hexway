//! A change to the side files as the settings app commits it, apart from
//! what the app says about it: each part, split by the file its keys are in,
//! is one step of that file's own history, recorded in the order of every
//! file's steps, and handed to that file's writer. Before Hexspan's file is
//! written, the ruler's copy that failed as the app started is tried again;
//! while it still fails, the part holds in the store and is not saved, so the
//! ruler's old keys are never lost to a new file. Once it lands, the side
//! reads the file it made with its own changes replayed on top.

// -- Std Imports --
use std::sync::mpsc::Sender;
use std::time::{Instant, SystemTime};

// -- Crate Imports --
use super::SettingsFile;
use super::sides::settings_file_of;
use crate::app::settings_writer::WriterCommand;
use crate::app::state::settings_window::{LastStep, SettingsApp, joins};
use crate::config::{
    Amended, EditRefused, HexpickRefused, RulerCopy, SideFile, Step, StoreOperation, copy_ruler_once, is_answer, read_settings_bytes,
};
use crate::ui::StepRow;
use crate::ui::copy::Phrase;

/// One part of a change, as its side file took it.
#[derive(Debug)]
pub(in crate::app::state) struct SidePart {
    pub(in crate::app::state) file: SettingsFile,
    /// The step's serial; none when the part was refused or changed nothing.
    pub(in crate::app::state) recorded: Option<u64>,
    /// Why the part was refused: nothing of it holds.
    pub(in crate::app::state) refused: Option<EditRefused>,
    /// Why the file may not be saved: the part holds until Hexway ends.
    pub(in crate::app::state) not_saved: Option<HexpickRefused>,
    /// The ruler's copy still fails: the part holds and is not saved.
    pub(in crate::app::state) copy_failed: Option<RulerCopy>,
    /// The writer the part started, for the session's end.
    pub(in crate::app::state) started: Option<Sender<WriterCommand>>,
}

impl SettingsApp {
    /// Commit `parts`, each the operations of one side file, named `label`,
    /// each joining its file's step before it when the `coalesce` row changed
    /// a moment ago. A writer a part starts announces through `notify`.
    pub(in crate::app::state) fn commit_parts<Notify: Fn() + Clone + Send + 'static>(
        &mut self,
        label: &Phrase,
        parts: Vec<(SideFile, Vec<StoreOperation>)>,
        coalesce: Option<StepRow>,
        notify: &Notify,
    ) -> Vec<SidePart> {
        let now = (Instant::now(), SystemTime::now());
        let commit = |app: &mut SettingsApp, (file, operations): (SideFile, Vec<StoreOperation>)| {
            app.commit_part(settings_file_of(file), (label.clone(), &operations), coalesce, now, notify.clone())
        };
        parts.into_iter().map(|part| commit(self, part)).collect()
    }

    /// Commit one part to the side `file`, as `commit_parts` does.
    fn commit_part(
        &mut self,
        file: SettingsFile,
        (label, operations): (Phrase, &[StoreOperation]),
        coalesce: Option<StepRow>,
        (now, clock): (Instant, SystemTime),
        notify: impl Fn() + Send + 'static,
    ) -> SidePart {
        let copy_failed = self.settle_ruler_copy(file, clock);
        let mut part = SidePart { file, recorded: None, refused: None, not_saved: None, copy_failed, started: None };
        let Some(side) = self.side_mut(file) else {
            return part;
        };
        let joined = coalesce.and_then(|row| joins(side.last_step.as_ref(), row, now, side.history.newest_serial()));
        let committed = match side.session.as_mut().map(|session| session.commit(operations)) {
            Some(Ok(committed)) => committed,
            Some(Err(refused)) => {
                part.refused = Some(refused);
                return part;
            }
            None => return part,
        };
        let changes = committed.changes.into_iter().filter(|change| !is_answer(change)).collect();
        let step = Step { label, changes };
        if !step.changes.is_empty() {
            let mut order_entry = None;
            match joined {
                Some(serial) => match side.history.amend_newest(serial, step) {
                    Amended::Kept(serial) => part.recorded = Some(serial),
                    Amended::TooLarge | Amended::Emptied => order_entry = Some(None),
                    Amended::NotNewest => {}
                },
                None => {
                    part.recorded = side.history.record(step);
                    if let (Some(_), Some(id)) = (part.recorded, side.history.newest_undo_id()) {
                        order_entry = Some(Some(id));
                    }
                }
            }
            side.last_step = part.recorded.zip(coalesce).map(|(serial, row)| LastStep { row, at: now, serial });
            match order_entry {
                Some(Some(id)) => self.hexpick.order.recorded(file, id),
                Some(None) => self.hexpick.order.taken_off(file),
                None => {}
            }
        }
        part.not_saved = committed.refused;
        if let (None, Some(snapshot)) = (&part.copy_failed, committed.snapshot) {
            part.started = self.side_mut(file).and_then(|side| side.hand_to_writer(snapshot, notify));
        }
        part
    }

    /// Try again the ruler's copy Hexspan's side still owes, before `file`
    /// is written: when it lands, or Hexspan's file appeared meanwhile, the
    /// side reads that file with its own changes replayed. Returns the copy's
    /// failure while it still fails.
    pub(in crate::app::state) fn settle_ruler_copy(&mut self, file: SettingsFile, now: SystemTime) -> Option<RulerCopy> {
        if file != SettingsFile::Hexspan || self.hexspan.copy_owed.is_none() {
            return None;
        }
        let copied = copy_ruler_once((self.hexpick.paths.as_ref(), self.hexspan.paths.as_ref()), now);
        if matches!(copied, RulerCopy::Unreadable(_) | RulerCopy::NotSaved(_)) {
            self.hexspan.copy_owed = Some(copied.clone());
            return Some(copied);
        }
        let side = &mut self.hexspan;
        side.copy_owed = None;
        if let (Some(paths), Some(session)) = (side.paths.as_ref(), side.session.as_mut()) {
            if let Ok(bytes) = read_settings_bytes(&paths.settings_file) {
                // What is left to save goes with the next snapshot.
                let _reloaded = session.changed_on_disk(bytes);
            }
        }
        None
    }
}
