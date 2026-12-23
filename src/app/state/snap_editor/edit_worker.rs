//! The `snap-edit` worker: what an editor writes, off the UI thread, in the
//! multithreaded apartment, started on first use. A job writes a person's
//! file: the image is encoded, its bytes go to a partial file beside the
//! target once the volume has room, the partial's identity is read, and the
//! partial then replaces the target in one step, or takes a new numbered
//! name beside it. A replace that must find the target unchanged checks it
//! last, against what it was known to be; a refused or failed replace
//! leaves the target whole and takes the partial away (`replace`). A job
//! with a history entry has the entry follow its file (`history`). It also
//! reads a file's identity, encodes for the clipboard, and has a
//! clipboard-only entry follow the image the clipboard took. Jobs are served
//! in order, each answer signalled at once, and every job handed over is
//! served before it stops, unless the stop is forced (`stopping`); a job
//! that panics answers as failed, a follow's as its own.

// Submodules.
mod replace;
mod stopping;

// -- Std Imports --
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

// -- Crate Imports --
use super::super::screen_tool::snap_save::{SaveFailure, save_file};
use super::history::{EntryEdit, follow_kept, keep_beside, replace_noted};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{
    FileIdentity, FileLook, ImagePixels, ReplaceRefused, SystemEvent, WorkerPoster, encode_image, file_identity, free_space,
    is_network_path,
};
use crate::screen_tools::FileKind;

pub(super) use replace::{check, drop_partial, stage, swap};
use replace::replace_through_partial;

/// What a file was known to be when it was last read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expected {
    Known(FileIdentity),
    /// Nothing was there.
    Missing,
    /// It could not be read: a network path, which is never probed, a drive
    /// not ready, or a refusal.
    Unchecked,
}

/// Why the capture's file is not written over, or beside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Mismatch {
    /// Another file, or the same one written since, is at its path.
    Changed,
    /// It is now at this path, on the same volume.
    Moved(PathBuf),
    Missing,
    /// It cannot be checked, so it is not replaced blind.
    Unchecked,
    /// The capture went to no file.
    NoFile,
    /// The folder it was saved in is gone.
    NoFolder,
}

/// Where a job writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WriteTo {
    /// Replace the file at `target`, only while it is still `expected`;
    /// `None` when the person chose it in the Save dialog, which asked.
    Replace { target: PathBuf, expected: Option<Expected> },
    /// A new file in `folder` named after `stem`, numbered when taken.
    Beside { folder: PathBuf, stem: String },
}

/// One job for the worker.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum EditJob {
    /// Read what the file at the path is now.
    Look(PathBuf),
    /// Encode the image as a PNG.
    Encode(ImagePixels),
    /// Encode the image and write it.
    Write { image: ImagePixels, to: WriteTo },
    /// Encode the image for the clipboard to follow the document.
    Follow(ImagePixels),
    /// The clipboard took the image: its clipboard-only entry follows it.
    Raise(ImagePixels),
}

/// A job, the editor that asked for it, and the history entry it changes.
pub(super) struct EditRequest {
    pub(super) editor: u32,
    pub(super) job: EditJob,
    pub(super) entry: Option<EntryEdit>,
}

/// A file written: where, and what it now is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Written {
    pub(super) path: PathBuf,
    pub(super) identity: Expected,
}

/// Why a file was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WriteFailure {
    NotEncoded(String),
    /// The target is no longer the file it was known to be, or its folder
    /// is gone.
    Refused(Mismatch),
    Save(SaveFailure),
    Replace(ReplaceRefused),
}

/// What a job came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum EditAnswer {
    Looked(Expected),
    /// The PNG, or why the image could not be encoded.
    Encoded(Result<Arc<[u8]>, String>),
    Written(Result<Written, WriteFailure>),
    /// The PNG the clipboard follows the document with, or none, said in
    /// the error stream.
    Followed(Option<Arc<[u8]>>),
    /// A clipboard-only entry followed its image, or said why not.
    Raised,
    /// The job panicked, so it came to nothing.
    Failed,
}

/// The answer to one request.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct EditOutcome {
    pub(super) editor: u32,
    pub(super) answer: EditAnswer,
}

/// The running worker, what it answered, and how many jobs handed over have
/// not answered yet.
pub(super) struct EditWorker {
    worker: RequestWorker<EditRequest>,
    outcomes: OutcomeQueue<EditOutcome>,
    pending: Cell<usize>,
}

impl EditWorker {
    /// Start the worker; each answer wakes the UI thread through `poster`.
    pub(super) fn spawn(poster: WorkerPoster) -> Result<EditWorker, WorkerSpawnError> {
        Self::start(move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: an editor's output could not be reported: {error}");
            }
        })
    }

    /// Start the worker; `notify` wakes whoever waits on its answers.
    pub(super) fn start(notify: impl Fn() + Send + 'static) -> Result<EditWorker, WorkerSpawnError> {
        let outcomes = outcome_queue();
        let worker = RequestWorker::spawn_multithreaded(
            "snap-edit",
            ServeOrder::InOrderPromptly,
            Arc::clone(&outcomes),
            notify,
            |request: EditRequest, _| {
                let failed = failed_answer(&request.job);
                guarded(request.editor, failed, || serve(request.job, request.entry))
            },
        )?;
        Ok(EditWorker { worker, outcomes, pending: Cell::new(0) })
    }

    /// Ask for a job. Returns false when the worker has stopped.
    pub(super) fn request(&self, request: EditRequest) -> bool {
        let taken = self.worker.request(request);
        self.pending.set(self.pending.get() + usize::from(taken));
        taken
    }

    /// The jobs answered since the last look.
    pub(super) fn answered(&self) -> Vec<EditOutcome> {
        let answered = take_outcomes(&self.outcomes);
        self.pending.set(self.pending.get().saturating_sub(answered.len()));
        answered
    }

    /// Whether the worker's thread has ended, so no answer comes again.
    pub(super) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }
}

/// Editor `editor`'s answer from `serve`, or `failed` when it panicked,
/// so the editor always hears back.
fn guarded(editor: u32, failed: EditAnswer, serve: impl FnOnce() -> EditAnswer) -> EditOutcome {
    let answer = catch_unwind(AssertUnwindSafe(serve)).unwrap_or_else(|_| {
        eprintln!("hexway: an editor's output job panicked; it came to nothing");
        failed
    });
    EditOutcome { editor, answer }
}

/// What `job` answers when it came to nothing: the clipboard's follow and
/// its entry hear it as theirs, so an output under way is never failed by it.
pub(super) fn failed_answer(job: &EditJob) -> EditAnswer {
    match job {
        EditJob::Follow(_) => EditAnswer::Followed(None),
        EditJob::Raise(_) => EditAnswer::Raised,
        EditJob::Look(_) | EditJob::Encode(_) | EditJob::Write { .. } => EditAnswer::Failed,
    }
}

fn serve(job: EditJob, entry: Option<EntryEdit>) -> EditAnswer {
    match job {
        EditJob::Look(path) => EditAnswer::Looked(look(&path)),
        EditJob::Encode(image) => EditAnswer::Encoded(encode(&image).map(Arc::from)),
        EditJob::Follow(image) => EditAnswer::Followed(match encode(&image) {
            Ok(png) => Some(Arc::from(png)),
            Err(reason) => {
                eprintln!("hexway: the edited image could not be encoded for the clipboard ({reason})");
                None
            }
        }),
        EditJob::Raise(image) => {
            if let Some(EntryEdit::Follow(entry)) = &entry {
                follow_kept(entry, &image);
            }
            EditAnswer::Raised
        }
        EditJob::Write { image, to } => EditAnswer::Written(write(&image, to, entry.as_ref())),
    }
}

fn encode(image: &ImagePixels) -> Result<Vec<u8>, String> {
    encode_image(image).map_err(|refusal| format!("{refusal:?}"))
}

/// The file at `path` now; a network path is never probed.
fn current(path: &Path) -> FileLook<FileIdentity> {
    if is_network_path(&path.to_string_lossy()) { FileLook::NotReady } else { file_identity(path) }
}

/// What the file at `path` is known to be now.
pub(super) fn look(path: &Path) -> Expected {
    match current(path) {
        FileLook::Found(identity) => Expected::Known(identity),
        FileLook::Absent => Expected::Missing,
        FileLook::NotReady | FileLook::Refused(_) => Expected::Unchecked,
    }
}

/// Write `image` to `to`; with `entry`, its history entry follows the file
/// written over, or a new one is kept for the file written beside or where
/// Save as chose.
fn write(image: &ImagePixels, to: WriteTo, entry: Option<&EntryEdit>) -> Result<Written, WriteFailure> {
    let png = encode(image).map_err(WriteFailure::NotEncoded)?;
    match (to, entry) {
        (WriteTo::Replace { target, expected }, Some(EntryEdit::Follow(entry))) => {
            replace_noted(&target, expected, (image, &png), entry, &mut |_| {})
        }
        (WriteTo::Replace { target, expected }, entry) => {
            let written = replace_through_partial(&target, expected, &png)?;
            if let Some(EntryEdit::Beside(entry)) = entry {
                keep_beside(entry, image);
            }
            Ok(written)
        }
        (WriteTo::Beside { folder, stem }, entry) => {
            let saved = save_file(&folder, &stem, FileKind::Still, &png, free_space(&folder), SystemTime::now());
            let path = saved.map_err(|failure| match failure {
                SaveFailure::NoFolder => WriteFailure::Refused(Mismatch::NoFolder),
                failure => WriteFailure::Save(failure),
            })?;
            if let Some(EntryEdit::Beside(entry)) = entry {
                keep_beside(entry, image);
            }
            Ok(Written { identity: look(&path), path })
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::replace::guard;
    use super::{
        EditAnswer, EditJob, EditRequest, EditWorker, Expected, Mismatch, WriteFailure, WriteTo, Written, failed_answer,
        guarded, look, replace_through_partial,
    };
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ComApartment, FileIdentity, FileLook, ImagePixels, ReplaceRefused};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const ID: [u8; 16] = [7; 16];

    fn identity(size: u64, written: u64, id: Option<[u8; 16]>) -> FileIdentity {
        FileIdentity { size, written, volume: 1, id, serial: Some(1) }
    }

    fn image() -> ImagePixels {
        ImagePixels::new(2, 2, vec![0x40; 16]).expect("a 2 x 2 image")
    }

    /// Write `image` to `to` with no history entry.
    fn write(image: &ImagePixels, to: WriteTo) -> Result<Written, WriteFailure> {
        super::write(image, to, None)
    }

    fn names(scratch: &ScratchDirectory) -> Vec<String> {
        let mut found: Vec<String> = std::fs::read_dir(&scratch.path)
            .expect("read")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn the_file_is_replaced_only_while_it_is_the_one_known() {
        let known = Expected::Known(identity(10, 5, Some(ID)));
        let nowhere = |_| None;
        assert_eq!(guard(known, FileLook::Found(identity(10, 5, Some(ID))), nowhere), Ok(()));
        assert_eq!(guard(known, FileLook::Found(identity(11, 5, Some(ID))), nowhere), Err(Mismatch::Changed), "its size");
        assert_eq!(guard(known, FileLook::Found(identity(10, 6, Some(ID))), nowhere), Err(Mismatch::Changed), "its last write");
        assert_eq!(guard(known, FileLook::Found(identity(10, 5, Some([8; 16]))), nowhere), Err(Mismatch::Changed), "another file");
        assert_eq!(guard(known, FileLook::Absent, nowhere), Err(Mismatch::Missing));
        let there = PathBuf::from(r"C:\Elsewhere\shot.png");
        assert_eq!(guard(known, FileLook::Absent, |id| (id == ID).then(|| there.clone())), Err(Mismatch::Moved(there)));
        assert_eq!(guard(known, FileLook::NotReady, nowhere), Err(Mismatch::Unchecked));
        assert_eq!(guard(known, FileLook::Refused(5), nowhere), Err(Mismatch::Unchecked));
        assert_eq!(guard(Expected::Unchecked, FileLook::Found(identity(10, 5, Some(ID))), nowhere), Err(Mismatch::Unchecked));
        assert_eq!(guard(Expected::Missing, FileLook::Absent, nowhere), Err(Mismatch::Missing));
        let no_id = Expected::Known(identity(10, 5, None));
        assert_eq!(guard(no_id, FileLook::Found(identity(10, 5, None)), nowhere), Ok(()), "FAT keeps no id");
        assert_eq!(guard(no_id, FileLook::Absent, |_| panic!("no id to look for")), Err(Mismatch::Missing));
    }

    #[test]
    fn a_replace_goes_through_a_real_partial_and_keeps_the_partial_identity() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_replace");
        let target = scratch.write("Screenshot 2026-11-20 101500.png", b"the raw capture");
        let expected = look(&target);
        let to = WriteTo::Replace { target: target.clone(), expected: Some(expected) };
        let written = write(&image(), to).expect("replaced");
        let png = std::fs::read(&target).expect("read");
        assert!(png.starts_with(b"\x89PNG"), "the edited image is at the capture's name");
        assert_eq!(written.path, target);
        assert_eq!(written.identity, look(&target), "what the next Done expects");
        assert_eq!(names(&scratch), ["Screenshot 2026-11-20 101500.png"], "no partial stays");
        let again = WriteTo::Replace { target: target.clone(), expected: Some(written.identity) };
        assert!(write(&image(), again).is_ok(), "a second Done replaces its own file");
    }

    #[test]
    fn a_changed_file_is_not_replaced_and_its_partial_goes() {
        let scratch = ScratchDirectory::new("snap_edit_changed");
        let target = scratch.write("shot.png", b"raw");
        let expected = look(&target);
        std::fs::write(&target, b"edited elsewhere").expect("written");
        let refused = replace_through_partial(&target, Some(expected), b"png");
        assert_eq!(refused, Err(WriteFailure::Refused(Mismatch::Changed)));
        assert_eq!(std::fs::read(&target).expect("read"), b"edited elsewhere");
        assert_eq!(names(&scratch), ["shot.png"]);
    }

    #[test]
    fn a_failed_replace_keeps_the_target_whole_and_deletes_the_partial() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("snap_edit_held");
        let target = scratch.write("shot.png", b"raw");
        let expected = look(&target);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        let failed = replace_through_partial(&target, Some(expected), b"png");
        drop(held);
        assert_eq!(failed, Err(WriteFailure::Replace(ReplaceRefused::InUse)));
        assert_eq!(std::fs::read(&target).expect("read"), b"raw");
        assert_eq!(names(&scratch), ["shot.png"], "the partial is gone");
    }

    #[test]
    fn keep_both_writes_a_new_numbered_file_and_never_replaces() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_edit_both");
        let raw = scratch.write("shot.png", b"raw");
        scratch.write("shot (edited).png", b"an earlier edit");
        let to = || WriteTo::Beside { folder: scratch.path.clone(), stem: "shot (edited)".to_owned() };
        let first = write(&image(), to()).expect("written");
        let second = write(&image(), to()).expect("written");
        assert_eq!(first.path, scratch.path.join("shot (edited) (2).png"));
        assert_eq!(second.path, scratch.path.join("shot (edited) (3).png"));
        assert_eq!(std::fs::read(&raw).expect("read"), b"raw");
        assert_eq!(std::fs::read(scratch.path.join("shot (edited).png")).expect("read"), b"an earlier edit");
        let gone = WriteTo::Beside { folder: scratch.path.join("gone"), stem: "shot (edited)".to_owned() };
        assert_eq!(write(&image(), gone), Err(WriteFailure::Refused(Mismatch::NoFolder)), "Save as asks instead");
    }

    #[test]
    fn a_job_that_panics_answers_as_failed_and_a_follow_hears_it_as_its_own() {
        let answered = guarded(4, failed_answer(&EditJob::Look("a.png".into())), || panic!("a job that breaks"));
        assert_eq!((answered.editor, answered.answer), (4, EditAnswer::Failed));
        let looked = guarded(5, EditAnswer::Failed, || EditAnswer::Looked(Expected::Missing));
        assert_eq!(looked.answer, EditAnswer::Looked(Expected::Missing));
        let follow = guarded(6, failed_answer(&EditJob::Follow(image())), || panic!("a follow that breaks"));
        assert!(matches!(follow.answer, EditAnswer::Followed(None)), "never an output's failure");
        assert_eq!(failed_answer(&EditJob::Raise(image())), EditAnswer::Raised);
    }

    #[test]
    fn every_job_handed_over_is_served_when_the_worker_stops() {
        let scratch = ScratchDirectory::new("snap_edit_stop");
        let mut worker = EditWorker::start(|| {}).expect("a worker");
        let outcomes = Arc::clone(&worker.outcomes);
        for editor in 0..4 {
            let to = WriteTo::Beside { folder: scratch.path.clone(), stem: "shot (edited)".to_owned() };
            assert!(worker.request(EditRequest { editor, job: EditJob::Write { image: image(), to }, entry: None }));
        }
        worker.signal_stop(false);
        assert!(worker.finish_by(Instant::now() + Duration::from_secs(60)), "it stopped");
        let answers = std::mem::take(&mut *outcomes.lock().expect("answers"));
        assert_eq!(answers.iter().map(|outcome| outcome.editor).collect::<Vec<_>>(), [0, 1, 2, 3], "in order");
        assert!(answers.iter().all(|outcome| matches!(outcome.answer, EditAnswer::Written(Ok(Written { .. })))));
        assert_eq!(names(&scratch).len(), 4);
    }
}
