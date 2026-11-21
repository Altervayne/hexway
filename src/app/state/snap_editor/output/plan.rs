//! An editor's output as a plan: what was asked, where it stands, and what
//! it comes to once the capture's own save and history note have answered.
//! Copy goes ahead at once; Done waits for them. Done with nothing changed
//! since it was opened closes; with saving off it goes to the clipboard and
//! the history's copy; Replace writes over the capture's file only while it
//! is the one known, reading it once more first when it could not be read;
//! Keep both writes beside it; with no file to write over, or one that is no
//! longer the capture's, Done asks with Save as and says why. The flattened
//! image is kept for the clipboard and for a Save as that follows a refused
//! replace, so it is drawn once.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::super::edit_worker::{EditJob, Expected, Mismatch, WriteTo};
use super::super::flatten::Flatten;
use crate::config::EditorDone;
use crate::config::module_history::EntryId;
use crate::platform::ImagePixels;
use crate::screen_tools::VirtualRect;

/// What a person asked of an editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Copy,
    SaveAs,
    Done(EditorDone),
}

/// The capture an editor opened on, as its output needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct Facts {
    /// The still's serial, which its own answers name.
    pub(in crate::app::state) capture: u64,
    /// Whether it was to be saved to a file.
    pub(in crate::app::state) saving: bool,
    /// The name it was saved under, without its extension.
    pub(in crate::app::state) stem: String,
    pub(in crate::app::state) history: Option<EntryId>,
    /// An earlier capture opened again: its entry changes only on Done.
    pub(in crate::app::state) reopened: bool,
}

/// Where the capture's own save stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CaptureFile {
    /// Its save or history note has not answered.
    Awaited,
    /// Saved at the path, which is being read.
    Reading(PathBuf),
    /// Saved at the path, and the file there as last read or written.
    Saved(PathBuf, Expected),
    /// Not saved: saving off, the save failed, or it was lost.
    NoFile,
}

/// Where the flattened image goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Goal {
    /// The clipboard, and with Done the history's copy.
    Clipboard,
    Write(WriteTo),
}

#[derive(Debug)]
pub(super) enum Phase {
    /// Waiting for the capture's answers, then planned.
    Waiting,
    /// The Save dialog is open.
    Picking,
    /// The goal is set and wants the image.
    Ready,
    Flattening(Flatten),
    /// The worker has it.
    Working,
    /// The clipboard has it.
    Copying,
}

/// An output under way.
#[derive(Debug)]
pub(super) struct Run {
    pub(super) ask: Ask,
    pub(super) phase: Phase,
    pub(super) goal: Option<Goal>,
    /// Why the capture's file was not replaced, for the Save dialog.
    pub(super) reason: Option<Mismatch>,
    /// Done asked: the window closes once it is written.
    pub(super) closes: bool,
    /// Done asked to keep both, even once it asks with Save as.
    both: bool,
    /// The capture's file was read once more for this Done.
    relooked: bool,
    pub(super) image: Option<ImagePixels>,
}

/// What the app does next for an output.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    /// Nothing to write: the window closes.
    Close,
    /// Read what the capture's file is now.
    Look(PathBuf),
    /// Open the Save dialog, its title saying `reason`, in `folder`.
    Pick { reason: Option<Mismatch>, folder: Option<PathBuf> },
    /// Flatten the document.
    Flatten,
    /// The image is flattened already: hand this job on.
    Job(EditJob),
}

/// One editor's output.
#[derive(Debug)]
pub(super) struct EditorOutput {
    /// The editor's serial.
    pub(super) editor: u32,
    pub(super) facts: Facts,
    pub(super) file: CaptureFile,
    pub(super) run: Option<Run>,
    /// The image the last Done flattened, for the clipboard to follow as
    /// the window closes.
    pub(super) done: Option<ImagePixels>,
}

/// What `run`'s ask comes to with the capture's file at `file`, the
/// document `dirty` or not, the new file named `edited` beside it.
fn plan(run: &Run, saving: bool, dirty: bool, file: &CaptureFile, edited: &str) -> Result<Goal, Decision> {
    let folder = match (&run.reason, file) {
        (Some(Mismatch::NoFolder), _) => None,
        (Some(Mismatch::Moved(path)), _) | (_, CaptureFile::Saved(path, _)) => path.parent().map(Path::to_path_buf),
        _ => None,
    };
    let pick = |reason: Option<Mismatch>| Err(Decision::Pick { reason, folder: folder.clone() });
    match (run.ask, file) {
        (Ask::Copy, _) => Ok(Goal::Clipboard),
        (Ask::SaveAs, _) => pick(run.reason.clone()),
        (Ask::Done(_), _) if !dirty => Err(Decision::Close),
        (Ask::Done(_), _) if !saving => Ok(Goal::Clipboard),
        (Ask::Done(EditorDone::Replace), CaptureFile::Saved(path, expected)) => {
            Ok(Goal::Write(WriteTo::Replace { target: path.clone(), expected: Some(*expected) }))
        }
        (Ask::Done(EditorDone::Both), CaptureFile::Saved(path, _)) => {
            let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
            Ok(Goal::Write(WriteTo::Beside { folder, stem: edited.to_owned() }))
        }
        (Ask::Done(_), _) => pick(Some(Mismatch::NoFile)),
    }
}

/// The job that takes `image` to `goal`.
fn job_of(goal: &Goal, image: ImagePixels) -> EditJob {
    match goal {
        Goal::Clipboard => EditJob::Encode(image),
        Goal::Write(to) => EditJob::Write { image, to: to.clone() },
    }
}

impl EditorOutput {
    pub(super) fn new(editor: u32, facts: Facts) -> EditorOutput {
        EditorOutput { editor, facts, file: CaptureFile::Awaited, run: None, done: None }
    }

    /// The capture's file name, without its extension.
    pub(super) fn stem(&self) -> &str {
        &self.facts.stem
    }

    /// Whether an output is under way.
    pub(super) fn busy(&self) -> bool {
        self.run.is_some()
    }

    /// Done asked: the window closes once it is written.
    pub(super) fn closes(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.closes)
    }

    /// Start `ask`, unless an output is under way.
    pub(super) fn ask(&mut self, ask: Ask) -> bool {
        if self.run.is_some() {
            return false;
        }
        let (closes, both) = (matches!(ask, Ask::Done(_)), ask == Ask::Done(EditorDone::Both));
        self.run = Some(Run { ask, phase: Phase::Waiting, goal: None, reason: None, closes, both, relooked: false, image: None });
        true
    }

    /// Done asked to keep both: what it writes is a new entry's.
    pub(super) fn keeps_both(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.both)
    }

    /// End the output; Done keeps the image it flattened.
    pub(super) fn end(&mut self) {
        if let Some(run) = self.run.take().filter(|run| run.closes) {
            self.done = run.image;
        }
    }

    /// Still `capture` answered, saved at `saved` or not: when it is this
    /// editor's, waiting, the editor and the file it must read.
    pub(super) fn reach(&mut self, capture: u64, saved: Option<PathBuf>) -> Option<(u32, Option<PathBuf>)> {
        if capture != self.facts.capture || self.file != CaptureFile::Awaited {
            return None;
        }
        if let Some(stem) = saved.as_deref().and_then(Path::file_stem) {
            self.facts.stem = stem.to_string_lossy().into_owned();
        }
        self.file = saved.clone().map_or(CaptureFile::NoFile, CaptureFile::Reading);
        Some((self.editor, saved))
    }

    /// The capture's answers are lost: waiting for them, the editor goes on
    /// as if it was not saved. The editor, when it was waiting.
    pub(super) fn capture_lost(&mut self) -> Option<u32> {
        (self.file == CaptureFile::Awaited).then(|| {
            self.file = CaptureFile::NoFile;
            self.editor
        })
    }

    /// The capture's file was read as `expected`.
    pub(super) fn looked(&mut self, expected: Expected) {
        if let CaptureFile::Reading(path) = &self.file {
            self.file = CaptureFile::Saved(path.clone(), expected);
        }
    }

    /// The next step once the capture has answered, the document `dirty`
    /// or not, a new file named `edited`. Copy does not wait for it.
    pub(super) fn decide(&mut self, dirty: bool, edited: &str) -> Option<Decision> {
        let run = self.run.as_mut()?;
        if matches!(run.phase, Phase::Waiting) {
            if run.ask != Ask::Copy && matches!(self.file, CaptureFile::Awaited | CaptureFile::Reading(_)) {
                return None;
            }
            let replacing = run.ask == Ask::Done(EditorDone::Replace) && dirty && self.facts.saving;
            if let (true, false, CaptureFile::Saved(path, Expected::Unchecked)) = (replacing, run.relooked, &self.file) {
                let path = path.clone();
                (run.relooked, self.file) = (true, CaptureFile::Reading(path.clone()));
                return Some(Decision::Look(path));
            }
            match plan(run, self.facts.saving, dirty, &self.file, edited) {
                Ok(goal) => (run.goal, run.phase) = (Some(goal), Phase::Ready),
                Err(decision) => return Some(decision),
            }
        }
        if !matches!(run.phase, Phase::Ready) {
            return None;
        }
        let (Some(goal), Some(image)) = (&run.goal, &run.image) else {
            return Some(Decision::Flatten);
        };
        let job = job_of(goal, image.clone());
        run.phase = Phase::Working;
        Some(Decision::Job(job))
    }

    pub(super) fn picking(&mut self) {
        self.run.iter_mut().for_each(|run| run.phase = Phase::Picking);
    }

    pub(super) fn start_flatten(&mut self, area: VirtualRect) {
        self.run.iter_mut().for_each(|run| run.phase = Phase::Flattening(Flatten::new(area)));
    }

    pub(super) fn flatten_mut(&mut self) -> Option<&mut Flatten> {
        match self.run.as_mut().map(|run| &mut run.phase) {
            Some(Phase::Flattening(flatten)) => Some(flatten),
            _ => None,
        }
    }

    /// The document is flattened into `image`: the job taking it to its goal.
    pub(super) fn flattened(&mut self, image: ImagePixels) -> Option<EditJob> {
        let run = self.run.as_mut()?;
        run.image = Some(image.clone());
        run.phase = Phase::Working;
        run.goal.as_ref().map(|goal| job_of(goal, image))
    }

    /// The worker was handed a job of this output: whether it waits on it.
    pub(super) fn waits_on_worker(&self) -> bool {
        matches!(self.file, CaptureFile::Reading(_)) || self.run.as_ref().is_some_and(|run| matches!(run.phase, Phase::Working))
    }

    /// The flattened image and its `png` go to the clipboard: with saving
    /// off, the history entry whose image follows once the clipboard holds
    /// it, a reopened capture's only on Done.
    pub(super) fn copying(&mut self) -> Option<(ImagePixels, Option<EntryId>)> {
        let closes = self.closes();
        let run = self.run.as_mut()?;
        run.phase = Phase::Copying;
        let keep = if self.facts.saving || (self.facts.reopened && !closes) { None } else { self.facts.history.clone() };
        Some((run.image.clone()?, keep))
    }
}
