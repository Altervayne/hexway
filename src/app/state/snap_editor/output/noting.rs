//! The capture's history entry following what an editor's output writes.
//! Done over the capture's file gives the entry the edit's thumbnail and
//! size (`history`). A clipboard-only entry follows each image of the
//! editor the clipboard took, from Copy, from Done or from the clipboard's
//! own follow, and only once it took it: the image it keeps is always the
//! last one Hexsnap put there. Keep both notes a new entry for the file
//! written, beside the capture's or where Save as chose, once it is written,
//! and leaves the capture's as it was. What the entry had comes from the
//! history as last read, else from the capture itself; the worker reads it
//! once more before it writes.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::Arc;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::edit_worker::{EditAnswer, EditJob, EditRequest, WriteTo};
use super::super::history::{EntryEdit, EntryFollow, NewEntry};
use super::drive::Effect;
use super::plan::{CaptureFile, EditorOutput};
use crate::config::CaptureMode;
use crate::config::module_history::{
    EditedFacts, EntryBody, EntryId, FileReference, HistoryEntry, HistoryModule, Screenshot,
};
use crate::platform::ImagePixels;

/// What a write does to the capture's entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Noted {
    /// Done wrote over the capture's file: the entry follows it.
    Follows,
    /// Keep both wrote another file: a new entry is noted for it.
    New,
    Nothing,
}

/// What `output` writing to `to` does to the capture's entry.
fn noted(output: &EditorOutput, to: &WriteTo) -> Noted {
    let own = matches!((to, &output.file), (WriteTo::Replace { target, .. }, CaptureFile::Saved(path, _)) if path == target);
    match (output.closes(), own, output.keeps_both()) {
        (false, _, _) => Noted::Nothing,
        (true, true, _) => Noted::Follows,
        (true, false, true) => Noted::New,
        (true, false, false) => Noted::Nothing,
    }
}

/// An image the clipboard took, which a clipboard-only entry then keeps.
pub(super) struct Kept {
    pub(super) entry: EntryFollow,
    pub(super) image: ImagePixels,
    pub(super) png: Arc<[u8]>,
}

impl AppState {
    /// What `job`, asked by editor `editor`'s output, does to the history.
    pub(super) fn entry_edit(&mut self, editor: u32, job: &EditJob) -> Option<EntryEdit> {
        let output = self.snap_editors.outputs.each.iter().find(|output| output.editor == editor)?;
        let id = output.facts.history.clone()?;
        let EditJob::Write { image, to } = job else {
            return None;
        };
        match noted(output, to) {
            Noted::Follows => self.entry_follow(editor, id).map(EntryEdit::Follow),
            Noted::New => self.new_entry(editor, &id, (image.width(), image.height())).map(EntryEdit::Beside),
            Noted::Nothing => None,
        }
    }

    /// Editor `editor`'s clipboard-only entry, with saving off; a reopened
    /// capture's entry never follows the clipboard, only its Done.
    pub(super) fn kept_follow(&self, editor: u32) -> Option<EntryFollow> {
        let output = self.snap_editors.outputs.each.iter().find(|output| output.editor == editor)?;
        let id = output.facts.history.clone().filter(|_| !output.facts.saving && !output.facts.reopened)?;
        self.entry_follow(editor, id)
    }

    /// Entry `id`, editor `editor`'s capture's, to follow an edit.
    fn entry_follow(&self, editor: u32, id: EntryId) -> Option<EntryFollow> {
        let folder = self.history_folder(HistoryModule::Hexsnap)?;
        let was = match self.edited_was(&id) {
            Some((was, _)) => was,
            None => EditedFacts { file: None, size: self.capture_size(editor)?, rev: 0, at: None },
        };
        Some(EntryFollow { folder, id, was })
    }

    /// A new entry for editor `editor`'s edit of entry `id`, `size` pixels,
    /// kept until its file is written.
    fn new_entry(&mut self, editor: u32, id: &EntryId, size: (u32, u32)) -> Option<NewEntry> {
        let folder = self.history_folder(HistoryModule::Hexsnap)?;
        let mode = self.edited_was(id).map_or(CaptureMode::Region, |(_, mode)| mode);
        let (id, created) = self.history_id()?;
        let entry = NewEntry { folder, id, created, mode };
        let beside = &mut self.snap_editors.outputs.beside;
        beside.retain(|(held, _, _)| *held != editor);
        beside.push((editor, entry.clone(), size));
        Some(entry)
    }

    /// The size of the capture editor `editor` opened on.
    fn capture_size(&self, editor: u32) -> Option<(u32, u32)> {
        let instance = self.snap_editors.open.iter().find(|instance| instance.serial == editor)?;
        Some((instance.base.width(), instance.base.height()))
    }

    /// The clipboard took `kept`'s image for editor `editor`: its entry
    /// keeps the image through the history's writer, and its thumbnail and
    /// size follow on the worker. The editor's output takes nothing of it.
    pub(super) fn keep_followed(&mut self, editor: u32, kept: Kept) -> Effect {
        self.keep_edited_image(kept.entry.id.clone(), kept.png);
        let request = EditRequest { editor, job: EditJob::Raise(kept.image), entry: Some(EntryEdit::Follow(kept.entry)) };
        if !self.request_snap_edit(request) {
            eprintln!("hexway: the snap-edit worker stopped, so the history thumbnail does not follow the copied edit");
        }
        Effect::Quiet
    }

    /// Take in what the worker answered editor `editor` for the history and
    /// the clipboard's follow; the answer when its output takes it too.
    pub(super) fn edit_answered(&mut self, editor: u32, answer: EditAnswer) -> Option<EditAnswer> {
        let beside = &mut self.snap_editors.outputs.beside;
        match answer {
            EditAnswer::Followed(png) => {
                self.follow_encoded(editor, png);
                return None;
            }
            EditAnswer::Raised => return None,
            EditAnswer::Written(Ok(ref written)) => {
                if let Some(index) = beside.iter().position(|(held, _, _)| *held == editor) {
                    let (_, entry, size) = beside.remove(index);
                    self.note_beside(entry, size, written.path.clone());
                }
            }
            EditAnswer::Written(Err(_)) | EditAnswer::Failed => beside.retain(|(held, _, _)| *held != editor),
            EditAnswer::Looked(_) | EditAnswer::Encoded(_) => {}
        }
        Some(answer)
    }

    /// Note `entry`, an edited image `size` pixels written at `path`.
    fn note_beside(&mut self, entry: NewEntry, (width, height): (u32, u32), path: PathBuf) {
        let file = FileReference { path, size: 0, written: 0, file_id: None, volume: None };
        let edited = Some(entry.created);
        let shot = Screenshot { mode: entry.mode, width, height, file: Some(file), payload: None, edited, thumb_rev: 0 };
        self.note_history(HistoryEntry { id: entry.id, created: entry.created, body: EntryBody::Screenshot(shot) }, None);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::edit_worker::{EditAnswer, Expected, Mismatch, WriteFailure, WriteTo};
    use super::super::plan::{Ask, EditorOutput, Facts};
    use super::{Noted, noted};
    use crate::config::EditorDone;
    use std::path::PathBuf;

    fn capture() -> PathBuf {
        PathBuf::from(r"C:\Shots\shot.png")
    }

    /// An output whose capture is saved, asked `ask`.
    fn asked(ask: Ask) -> EditorOutput {
        let mut output = EditorOutput::new(1, Facts { capture: 7, saving: true, stem: "shot".to_owned(), history: None, reopened: false });
        output.reach(7, Some(capture()));
        output.looked(Expected::Missing);
        output.ask(ask);
        output
    }

    #[test]
    fn keep_both_notes_a_new_entry_even_once_it_asks_with_save_as_and_replace_follows_only_its_own_file() {
        let chosen = WriteTo::Replace { target: PathBuf::from(r"D:\elsewhere.png"), expected: None };
        let own = WriteTo::Replace { target: capture(), expected: None };
        let beside = WriteTo::Beside { folder: PathBuf::from(r"C:\Shots"), stem: "shot (edited)".to_owned() };
        let mut both = asked(Ask::Done(EditorDone::Both));
        assert_eq!(noted(&both, &beside), Noted::New);
        both.answer(EditAnswer::Written(Err(WriteFailure::Refused(Mismatch::NoFolder))));
        assert_eq!(noted(&both, &chosen), Noted::New, "the file Save as wrote is the new entry's");
        assert_eq!(noted(&both, &own), Noted::Follows, "written over the capture's own file");
        let replace = asked(Ask::Done(EditorDone::Replace));
        assert_eq!((noted(&replace, &own), noted(&replace, &chosen)), (Noted::Follows, Noted::Nothing));
        assert_eq!(noted(&asked(Ask::SaveAs), &chosen), Noted::Nothing, "Save as alone leaves the history");
    }
}
