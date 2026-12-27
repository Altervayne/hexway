//! What an editor's output asks outside the handler: the Save dialog, its
//! title saying why the capture's file was not replaced, and the clipboard
//! taking the flattened image. Each answer comes back through the outputs'
//! slot, with a wake of the work drain.

// -- Std Imports --
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::edit_worker::Mismatch;
use super::follow_state::{FollowCopy, Shown};
use super::line::Why;
use super::noting::Kept;
use super::plan::EditorOutput;
use crate::locale::TextKey;
use crate::platform::{
    CopyFailure, ImagePixels, SaveKind, SaveWords, SystemEvent, clipboard_sequence, copy_image, pick_save_path,
};

const SAVE_AS: TextKey = TextKey::new("hexsnap.editor_output_save_as");
const CHANGED: TextKey = TextKey::new("hexsnap.editor_output_changed");
const MOVED: TextKey = TextKey::new("hexsnap.editor_output_moved");
const MISSING: TextKey = TextKey::new("hexsnap.editor_output_missing");
const UNCHECKED: TextKey = TextKey::new("hexsnap.editor_output_unchecked");
const NO_FILE: TextKey = TextKey::new("hexsnap.editor_output_no_file");
const NO_FOLDER: TextKey = TextKey::new("hexsnap.editor_output_no_folder");
const PNG_TYPE: TextKey = TextKey::new("hexsnap.editor_output_type");

/// What came back from outside the handler for an editor.
pub(super) enum Outside {
    Picked(Result<Option<PathBuf>, String>),
    Copied(Result<(), CopyFailure>),
    /// The clipboard took the editor's image, showing the document as
    /// given, or the capture's, and whether its history has it; or it was
    /// not taken.
    Followed(FollowCopy, Option<Shown>, bool),
    /// A follow of the document as given landed.
    Landed(FollowCopy, Shown),
    /// The clipboard took an image its clipboard-only entry keeps.
    Kept(Kept),
}

/// The Save dialog's title for `reason`.
fn title_of(reason: Option<&Mismatch>) -> TextKey {
    match reason {
        None => SAVE_AS,
        Some(Mismatch::Changed) => CHANGED,
        Some(Mismatch::Moved(_)) => MOVED,
        Some(Mismatch::Missing) => MISSING,
        Some(Mismatch::Unchecked) => UNCHECKED,
        Some(Mismatch::NoFile) => NO_FILE,
        Some(Mismatch::NoFolder) => NO_FOLDER,
    }
}

impl AppState {
    /// The Save dialog over editor `editor`, outside the handler, its title
    /// saying `reason`, opening in `folder` on the name `edited`. With
    /// another dialog open the output ends, said in the status bar.
    pub(super) fn pick_edited_path(&mut self, editor: u32, (reason, folder): (Option<Mismatch>, Option<PathBuf>), edited: &str) {
        let Some(owner) = self.snap_editors.handle_of(editor) else {
            return;
        };
        if self.runs.dialog_open.get() {
            eprintln!("hexway: another dialog is open, so the Save dialog for the edited image was not shown");
            let effect = self.snap_editors.outputs.step(editor, |output| output.fail(Why::DialogOpen));
            return self.carry_out(editor, effect);
        }
        let catalog = self.catalog();
        let words = SaveWords {
            title: catalog.text(title_of(reason.as_ref())).to_owned(),
            file_type: catalog.text(PNG_TYPE).to_owned(),
            file_name: format!("{edited}.png"),
            kind: SaveKind::Png,
            folder,
        };
        self.snap_editors.outputs.find_mut(editor).into_iter().for_each(EditorOutput::picking);
        let (open, slot) = (Rc::clone(&self.runs.dialog_open), Rc::clone(&self.snap_editors.outputs.outside));
        let poster = self.host.handle().worker_poster();
        open.set(true);
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_save_path(owner, &words).map_err(|error| error.to_string());
            open.set(false);
            slot.borrow_mut().push((editor, Outside::Picked(picked)));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            eprintln!("hexway: the Save dialog could not be shown: {error}");
            let effect = self.snap_editors.outputs.step(editor, |output| output.fail(Why::Dialog));
            self.carry_out(editor, effect);
        }
    }

    /// Put editor `editor`'s flattened `image` and its `png` on the
    /// clipboard, outside the handler; the clipboard then holds what the
    /// document shows, for it to follow, and the clipboard-only entry keeps
    /// `kept` once it does.
    pub(super) fn copy_edited(&mut self, editor: u32, image: ImagePixels, png: Arc<[u8]>, kept: Option<Kept>) {
        let Some(instance) = self.snap_editors.open.iter().find(|instance| instance.serial == editor) else {
            return;
        };
        let (owner, shown) = (instance.handle, Shown::of(&instance.document));
        let (slot, poster) = (Rc::clone(&self.snap_editors.outputs.outside), self.host.handle().worker_poster());
        let scheduled = self.host.handle().run_outside_handler(move || {
            let copied = copy_image(owner, &image, &png);
            if copied.is_ok() {
                let mut slot = slot.borrow_mut();
                slot.push((editor, Outside::Followed(FollowCopy::Copied(clipboard_sequence()), Some(shown), true)));
                slot.extend(kept.map(|kept| (editor, Outside::Kept(kept))));
            }
            slot.borrow_mut().push((editor, Outside::Copied(copied)));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the edited image could not be copied: {error}");
            let effect = self.snap_editors.outputs.step(editor, |output| output.fail(Why::Clipboard));
            self.carry_out(editor, effect);
        }
    }
}
