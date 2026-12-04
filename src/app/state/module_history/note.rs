//! `note_history`, the seam every birth point calls, and the note each one
//! makes through it: an entry built from what came of the capture, the read,
//! the recording or the measure, sent to the writer with the payload it
//! keeps. A still is noted once its clipboard and save have answered, and a
//! later save only points its entry at the file; one a newer capture
//! replaced is noted when its late answer comes.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

// -- Crate Imports --
use super::super::AppState;
use crate::app::module_history::{
    CaptureNote, CaptureWrite, LateAnswer, NotePayload, WriterCommand, entry_of_measure, entry_of_recording,
    entry_of_recovered, text_note,
};
use crate::config::module_history::{EditedFacts, EntryBody, EntryId, EntryUpdate, HistoryEntry, HistoryModule, Sound};
use crate::config::{CaptureMode, RulerMode};
use crate::platform::ImagePixels;
use crate::ui::RecordEnd;

impl AppState {
    /// Note `entry` in the modules' history, with the payload it keeps.
    pub(in crate::app::state) fn note_history(&mut self, entry: HistoryEntry, payload: Option<NotePayload>) {
        let created = entry.created;
        self.module_history.send(WriterCommand::Add(entry, payload));
        self.light_history_pip(created);
    }

    /// Keep `png`, an edit of still entry `id`'s image, as the image the
    /// entry keeps, through the writer's queue behind the entry's own add;
    /// its size follows in a record of its own, which applies only while
    /// the entry keeps an image.
    pub(in crate::app::state) fn keep_edited_image(&mut self, id: EntryId, png: Arc<[u8]>) {
        let bytes = png.len() as u64;
        self.module_history.send(WriterCommand::Image(id.clone(), png));
        self.module_history.send(WriterCommand::Facts(EntryUpdate::payload_kept(&id, bytes)));
    }

    /// What still entry `id` had that an edit changes, and its mode, as the
    /// history was last read; `None` when it was not read yet.
    pub(in crate::app::state) fn edited_was(&self, id: &EntryId) -> Option<(EditedFacts, CaptureMode)> {
        match &self.module_history.known.entry(id)?.body {
            EntryBody::Screenshot(shot) => {
                let was = EditedFacts { file: None, size: (shot.width, shot.height), rev: shot.thumb_rev, at: shot.edited };
                Some((was, shot.mode))
            }
            EntryBody::Recording(_) | EntryBody::Text(_) | EntryBody::Measure(_) => None,
        }
    }

    /// What recording entry `id` was recorded with, as the history was last
    /// read; `None` when it was not read yet or `id` is not a recording.
    pub(in crate::app::state) fn recorded_with(&self, id: &EntryId) -> Option<Sound> {
        match &self.module_history.known.entry(id)?.body {
            EntryBody::Recording(recording) => Some(recording.sound),
            EntryBody::Screenshot(_) | EntryBody::Text(_) | EntryBody::Measure(_) => None,
        }
    }

    /// The folder of `module`'s store; `None` when `%LOCALAPPDATA%` is unset.
    pub(in crate::app::state) fn history_folder(&self, module: HistoryModule) -> Option<PathBuf> {
        self.module_history.folders.as_ref().map(|folders| folders.of(module).to_owned())
    }

    /// Keep still `serial`'s `image` for its history thumbnail, entry
    /// `id`'s, until it is asked for.
    pub(in crate::app::state) fn hold_history_master(&mut self, serial: u64, image: ImagePixels, id: EntryId) {
        self.module_history.masters_waiting.push((serial, image, id));
    }

    /// Still `serial`'s pixels and entry id kept for its history thumbnail,
    /// taken.
    pub(in crate::app::state) fn take_history_master(&mut self, serial: u64) -> Option<(ImagePixels, EntryId)> {
        let waiting = &mut self.module_history.masters_waiting;
        let index = waiting.iter().position(|(held, _, _)| *held == serial)?;
        let (_, image, id) = waiting.remove(index);
        Some((image, id))
    }

    /// Let go of every still's pixels kept for its history thumbnail: the
    /// worker that was to make them is gone.
    pub(in crate::app::state) fn drop_history_masters(&mut self) {
        self.module_history.masters_waiting.clear();
    }

    /// A new entry id at the present second, with that second.
    pub(in crate::app::state) fn history_id(&mut self) -> Option<(EntryId, i64)> {
        self.module_history.new_id(SystemTime::now())
    }

    /// Start the history's writer once the app has started, at a moment no
    /// capture waits on.
    pub(in crate::app::state) fn start_module_history(&mut self) {
        self.module_history.start_writer();
    }

    /// Note what a still came to: its entry the first time, saved to
    /// `saved` or keeping `png`; after that, only a save into a file.
    pub(in crate::app::state) fn note_capture(&mut self, note: &mut CaptureNote, saved: Option<&Path>, png: Option<&Arc<[u8]>>) {
        let write = note.write(saved, png);
        self.note_capture_write(write);
    }

    /// The still `serial`, replaced by a newer capture before its answers
    /// came, with its PNG once encoded and whether a save was asked for it.
    pub(in crate::app::state) fn keep_replaced_capture(&mut self, serial: u64, note: CaptureNote, png: Option<Arc<[u8]>>, saving: bool) {
        let write = self.module_history.replaced.replaced(serial, note, png, saving);
        self.note_capture_write(write);
    }

    /// A late `answer` for still `serial`, which a newer capture replaced.
    pub(in crate::app::state) fn note_late_capture(&mut self, serial: u64, answer: LateAnswer) {
        let write = self.module_history.replaced.answered(serial, answer);
        self.note_capture_write(write);
    }

    fn note_capture_write(&mut self, write: CaptureWrite) {
        match write {
            CaptureWrite::Add(entry, payload) => self.note_history(entry, payload),
            CaptureWrite::Saved(id, path) => self.module_history.send(WriterCommand::Saved(id, path)),
            CaptureWrite::Nothing => {}
        }
    }

    /// Note `text` read from the screen, kept in full only when Hexsnap's
    /// file says now to keep read text.
    pub(in crate::app::state) fn note_text_read(&mut self, text: &str) {
        if let Some((id, created)) = self.history_id() {
            let (entry, payload) = text_note(id, created, text, &self.settings_app.hexsnap_settings());
            self.note_history(entry, payload);
        }
    }

    /// Note a recording that ended as `end`, its file at `path`, when it
    /// saved one.
    pub(in crate::app::state) fn note_recording_end(&mut self, end: &RecordEnd, path: Option<&Path>) {
        let Some(entry) = self.history_id().and_then(|(id, created)| entry_of_recording(id, created, end, path)) else {
            return;
        };
        self.note_history(entry, None);
    }

    /// Note each recording a crash cut short, saved at `paths`.
    pub(in crate::app::state) fn note_recovered(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if let Some((id, created)) = self.history_id() {
                self.note_history(entry_of_recovered(id, created, path), None);
            }
        }
    }

    /// Note a measure `size` pixels across and down in `mode` that copied
    /// `copied`.
    pub(in crate::app::state) fn note_measure(&mut self, mode: RulerMode, size: (u32, u32), copied: &str) {
        if let Some((id, created)) = self.history_id() {
            self.note_history(entry_of_measure(id, created, mode, size, copied), None);
        }
    }
}
