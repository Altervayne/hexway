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
    entry_of_recovered, entry_of_text,
};
use crate::config::RulerMode;
use crate::config::module_history::{EntryId, HistoryEntry};
use crate::ui::RecordEnd;

/// Whether text read from the screen is kept in full beside its entry: off,
/// as no setting turns it on, so text keeps its counts only.
fn keeps_read_text() -> bool {
    false
}

impl AppState {
    /// Note `entry` in the modules' history, with the payload it keeps.
    pub(in crate::app::state) fn note_history(&mut self, entry: HistoryEntry, payload: Option<NotePayload>) {
        self.module_history.send(WriterCommand::Add(entry, payload));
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

    /// Note `text` read from the screen.
    pub(in crate::app::state) fn note_text_read(&mut self, text: &str) {
        if let Some((id, created)) = self.history_id() {
            let (entry, payload) = entry_of_text(id, created, text, keeps_read_text());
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
