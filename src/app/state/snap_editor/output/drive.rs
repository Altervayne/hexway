//! What each answer makes of an editor's output, as an effect the app then
//! carries out: the worker's, the clipboard's and the Save dialog's, and the
//! worker lost. Every way an output fails ends it with its line, so an
//! editor never stays busy; a capture's file whose read was lost counts as
//! not saved.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::Arc;

// -- Crate Imports --
use super::super::edit_worker::{EditAnswer, EditJob, WriteFailure, WriteTo, Written};
use super::line::{Line, Why};
use super::plan::{Ask, CaptureFile, EditorOutput, Goal, Phase};
use crate::config::module_history::EntryId;
use crate::platform::{CopyFailure, ImagePixels};

/// What the app does for an output after an answer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Effect {
    /// Move the output on: decide it, open the dialog, or flatten.
    Advance,
    /// Hand this job to the worker.
    Job(EditJob),
    /// Put the image and its PNG on the clipboard, first keeping the PNG as
    /// the image history entry `keep` holds, when set.
    Copy { image: ImagePixels, png: Arc<[u8]>, keep: Option<EntryId> },
    /// Written as Done asked: the document is saved and the window closes.
    Close,
    /// The output ended with this line in the status bar.
    Say(Line),
    /// The output ended, or nothing changed, with nothing to say.
    Quiet,
}

impl EditorOutput {
    /// End the output for `why`, said as a copy or a save that failed.
    pub(super) fn fail(&mut self, why: Why) -> Effect {
        let Some(run) = self.run.take() else {
            return Effect::Quiet;
        };
        let copy = match &run.goal {
            Some(goal) => *goal == Goal::Clipboard,
            None => run.ask == Ask::Copy || (run.closes && !self.facts.saving),
        };
        Effect::Say(if copy { Line::NotCopied(why) } else { Line::NotSaved(why) })
    }

    /// What the worker answered.
    pub(super) fn answer(&mut self, answer: EditAnswer) -> Effect {
        match answer {
            EditAnswer::Looked(expected) => {
                self.looked(expected);
                Effect::Advance
            }
            EditAnswer::Encoded(Ok(png)) => match self.copying() {
                Some((image, keep)) => Effect::Copy { image, png, keep },
                None => self.fail(Why::Stopped),
            },
            EditAnswer::Encoded(Err(reason)) => {
                eprintln!("hexway: the edited image could not be encoded as a PNG ({reason})");
                self.fail(Why::NotEncoded)
            }
            EditAnswer::Written(Ok(written)) => self.written(written),
            EditAnswer::Written(Err(WriteFailure::Refused(mismatch))) => {
                if let Some(run) = self.run.as_mut() {
                    (run.ask, run.reason, run.phase) = (Ask::SaveAs, Some(mismatch), Phase::Waiting);
                }
                Effect::Advance
            }
            EditAnswer::Written(Err(failure)) => {
                eprintln!("hexway: the edited image was not saved ({failure:?})");
                self.fail(Why::of_write(&failure))
            }
            // The clipboard's follow is taken before an output hears the answer.
            EditAnswer::Followed(_) | EditAnswer::Raised => Effect::Quiet,
            EditAnswer::Failed => self.lost(),
        }
    }

    /// The image was written: the capture's file, when that was it, is now
    /// known as written. Done closes the window; Save as says where.
    fn written(&mut self, written: Written) -> Effect {
        if let CaptureFile::Saved(path, expected) = &mut self.file {
            if *path == written.path {
                *expected = written.identity;
            }
        }
        let closes = self.closes();
        self.end();
        if closes {
            return Effect::Close;
        }
        let name = written.path.file_name().map(|name| name.to_string_lossy().into_owned());
        Effect::Say(Line::Saved(name.unwrap_or_default()))
    }

    /// What the clipboard answered: Done closes once it holds the image.
    pub(super) fn copied(&mut self, copied: Result<(), CopyFailure>) -> Effect {
        if let Err(failure) = copied {
            eprintln!("hexway: the edited image was not copied: {failure}");
            return self.fail(Why::of_copy(failure));
        }
        let closes = self.closes();
        self.end();
        if closes { Effect::Close } else { Effect::Say(Line::Copied) }
    }

    /// What the Save dialog answered: a path to write to, nothing chosen,
    /// or its failure.
    pub(super) fn picked(&mut self, picked: Result<Option<PathBuf>, String>) -> Effect {
        match (picked, self.run.as_mut()) {
            (Ok(Some(path)), Some(run)) => {
                (run.goal, run.phase) = (Some(Goal::Write(WriteTo::Replace { target: path, expected: None })), Phase::Ready);
                Effect::Advance
            }
            (Ok(_), _) => {
                self.end();
                Effect::Quiet
            }
            (Err(reason), _) => {
                eprintln!("hexway: the Save dialog failed ({reason}), so the edited image was not saved");
                self.fail(Why::Dialog)
            }
        }
    }

    /// What the worker had of this output is lost: a job not handed over,
    /// one that broke, or the worker ended. A capture's file being read
    /// counts as not saved, and the output ends.
    pub(super) fn lost(&mut self) -> Effect {
        if matches!(self.file, CaptureFile::Reading(_)) {
            self.file = CaptureFile::NoFile;
        }
        self.fail(Why::Stopped)
    }
}
