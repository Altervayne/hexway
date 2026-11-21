//! What each answer makes of an editor's output: every failure ends it with
//! its line, Done after Save as still replaces the capture, and Copy never
//! waits for the capture's save.

use super::drive::Effect;
use super::line::{Line, Why};
use super::plan::{Ask, Decision, EditorOutput, Facts};
use crate::app::state::screen_tool::snap_save::SaveFailure;
use crate::app::state::snap_editor::edit_worker::{EditAnswer, EditJob, Expected, Mismatch, WriteFailure, WriteTo, Written};
use crate::config::EditorDone;
use crate::config::module_history::EntryId;
use crate::platform::{CopyFailure, FileIdentity, ImagePixels, ReplaceRefused};
use std::path::PathBuf;
use std::sync::Arc;

const CAPTURE: u64 = 41;
const EDITED: &str = "Screenshot 2026-11-20 101500 (edited)";
const REPLACE: Ask = Ask::Done(EditorDone::Replace);

fn history() -> Option<EntryId> {
    EntryId::from_parts(1_794_560_400, 5, 1)
}

fn output(saving: bool) -> EditorOutput {
    EditorOutput::new(3, Facts { capture: CAPTURE, saving, stem: "Screenshot 2026-11-20 101500".to_owned(), history: history(), reopened: false })
}

fn path() -> PathBuf {
    PathBuf::from(r"C:\Shots\Screenshot 2026-11-20 101500.png")
}

fn image() -> ImagePixels {
    ImagePixels::new(1, 1, vec![0; 4]).expect("one pixel")
}

fn known(written: u64) -> Expected {
    Expected::Known(FileIdentity { size: 10, written, volume: 1, id: Some([7; 16]), serial: Some(1) })
}

/// An output whose capture was saved at `path()` and read as `expected`.
fn saved(expected: Expected) -> EditorOutput {
    let mut output = output(true);
    output.reach(CAPTURE, Some(path()));
    output.looked(expected);
    output
}

/// Ask `ask` of a changed document, flatten it, and give the job handed on.
fn job_of(output: &mut EditorOutput, ask: Ask) -> EditJob {
    assert!(output.ask(ask));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
    output.flattened(image()).expect("a job")
}

#[test]
fn done_waits_for_the_capture_save_and_note_and_outputs_go_one_at_a_time() {
    let mut output = output(true);
    assert!(output.ask(REPLACE));
    assert!(!output.ask(Ask::Copy), "one output at a time");
    assert_eq!(output.decide(true, EDITED), None, "the capture's save has not answered");
    assert_eq!(output.reach(CAPTURE + 1, Some(path())), None, "another still's answer");
    assert_eq!(output.reach(CAPTURE, Some(path())), Some((3, Some(path()))));
    assert_eq!(output.decide(true, EDITED), None, "its file is being read");
    assert_eq!(output.answer(EditAnswer::Looked(known(5))), Effect::Advance);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
    let Some(EditJob::Write { to, .. }) = output.flattened(image()) else { panic!("a write") };
    assert_eq!(to, WriteTo::Replace { target: path(), expected: Some(known(5)) });
    let written = Written { path: path(), identity: known(6) };
    assert_eq!(output.answer(EditAnswer::Written(Ok(written))), Effect::Close);
    assert!(!output.busy());
}

#[test]
fn copy_never_waits_for_the_capture_and_says_copied_and_touches_no_history() {
    let mut output = output(true);
    assert!(matches!(job_of(&mut output, Ask::Copy), EditJob::Encode(_)), "the capture has not answered");
    let png: Arc<[u8]> = Arc::from(&b"png"[..]);
    assert_eq!(output.answer(EditAnswer::Encoded(Ok(Arc::clone(&png)))), Effect::Copy { image: image(), png, keep: None });
    assert!(!output.waits_on_worker(), "the clipboard has it");
    assert_eq!(output.copied(Ok(())), Effect::Say(Line::Copied));
    assert!(!output.busy());
}

#[test]
fn with_saving_off_done_keeps_the_edit_in_the_history_first_then_copies_then_closes() {
    let mut output = output(false);
    output.ask(REPLACE);
    assert_eq!(output.decide(true, EDITED), None, "waits for the entry's own add");
    output.reach(CAPTURE, None);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
    assert!(matches!(output.flattened(image()), Some(EditJob::Encode(_))));
    let png: Arc<[u8]> = Arc::from(&b"png"[..]);
    let effect = output.answer(EditAnswer::Encoded(Ok(Arc::clone(&png))));
    assert_eq!(effect, Effect::Copy { image: image(), png, keep: history() });
    assert_eq!(output.copied(Ok(())), Effect::Close);
}

#[test]
fn copy_with_saving_off_has_the_entry_follow_as_done_does_and_done_keeps_its_flatten_for_the_close() {
    let mut output = output(false);
    assert!(matches!(job_of(&mut output, Ask::Copy), EditJob::Encode(_)));
    let png: Arc<[u8]> = Arc::from(&b"png"[..]);
    let effect = output.answer(EditAnswer::Encoded(Ok(Arc::clone(&png))));
    assert_eq!(effect, Effect::Copy { image: image(), png, keep: history() }, "the clipboard-only image follows the copy");
    assert_eq!(output.copied(Ok(())), Effect::Say(Line::Copied));
    assert_eq!(output.done, None, "a copy is no Done");
    let mut saved = saved(known(5));
    assert!(matches!(job_of(&mut saved, REPLACE), EditJob::Write { .. }));
    assert_eq!(saved.answer(EditAnswer::Written(Ok(Written { path: path(), identity: known(6) }))), Effect::Close);
    assert_eq!(saved.done, Some(image()), "the clipboard follows the close with Done's own flatten");
}

#[test]
fn done_with_nothing_changed_closes_and_with_no_file_asks_where() {
    let mut output = output(true);
    output.reach(CAPTURE, None);
    output.ask(REPLACE);
    assert_eq!(output.decide(false, EDITED), Some(Decision::Close));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Pick { reason: Some(Mismatch::NoFile), folder: None }));
}

#[test]
fn a_capture_whose_answers_are_lost_counts_as_not_saved() {
    let mut output = output(true);
    output.ask(REPLACE);
    assert_eq!(output.capture_lost(), Some(3));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Pick { reason: Some(Mismatch::NoFile), folder: None }));
    assert_eq!(output.capture_lost(), None, "once");
    let mut reached = saved(known(5));
    assert_eq!(reached.capture_lost(), None, "an editor whose capture answered keeps its file");
}

#[test]
fn save_as_then_done_still_replaces_the_capture() {
    let mut output = saved(known(5));
    assert!(output.ask(Ask::SaveAs));
    let Some(Decision::Pick { reason: None, folder }) = output.decide(true, EDITED) else { panic!("the dialog") };
    assert_eq!(folder, Some(PathBuf::from(r"C:\Shots")));
    output.picking();
    let chosen = PathBuf::from(r"C:\Kept\mine.png");
    assert_eq!(output.picked(Ok(Some(chosen.clone()))), Effect::Advance);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
    let Some(EditJob::Write { to, .. }) = output.flattened(image()) else { panic!("a write") };
    assert_eq!(to, WriteTo::Replace { target: chosen.clone(), expected: None });
    let effect = output.answer(EditAnswer::Written(Ok(Written { path: chosen, identity: known(1) })));
    assert_eq!(effect, Effect::Say(Line::Saved("mine.png".to_owned())), "Save as never closes nor counts as saved");
    let EditJob::Write { to, .. } = job_of(&mut output, REPLACE) else { panic!("a write") };
    assert_eq!(to, WriteTo::Replace { target: path(), expected: Some(known(5)) }, "the capture, as its own save left it");
}

#[test]
fn keep_both_writes_beside_and_a_folder_gone_asks_with_save_as() {
    let mut output = saved(Expected::Unchecked);
    let EditJob::Write { to, .. } = job_of(&mut output, Ask::Done(EditorDone::Both)) else { panic!("a write") };
    assert_eq!(to, WriteTo::Beside { folder: PathBuf::from(r"C:\Shots"), stem: EDITED.to_owned() });
    let refused = output.answer(EditAnswer::Written(Err(WriteFailure::Refused(Mismatch::NoFolder))));
    assert_eq!(refused, Effect::Advance);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Pick { reason: Some(Mismatch::NoFolder), folder: None }));
}

#[test]
fn a_refused_replace_asks_with_save_as_and_writes_the_image_already_drawn() {
    let mut output = saved(known(5));
    job_of(&mut output, REPLACE);
    let moved = PathBuf::from(r"C:\Kept\Screenshot 2026-11-20 101500.png");
    output.answer(EditAnswer::Written(Err(WriteFailure::Refused(Mismatch::Moved(moved.clone())))));
    let folder = Some(PathBuf::from(r"C:\Kept"));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Pick { reason: Some(Mismatch::Moved(moved)), folder }));
    output.picking();
    assert_eq!(output.decide(true, EDITED), None, "the dialog is open");
    let chosen = PathBuf::from(r"C:\Kept\mine.png");
    output.picked(Ok(Some(chosen.clone())));
    let Some(Decision::Job(EditJob::Write { to, .. })) = output.decide(true, EDITED) else { panic!("no second flatten") };
    assert_eq!(to, WriteTo::Replace { target: chosen.clone(), expected: None });
    let written = output.answer(EditAnswer::Written(Ok(Written { path: chosen, identity: Expected::Unchecked })));
    assert_eq!(written, Effect::Close, "Done closes once written");
}

#[test]
fn a_file_that_could_not_be_read_is_read_again_at_the_next_done_once() {
    let mut output = saved(Expected::Unchecked);
    output.ask(REPLACE);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Look(path())));
    assert!(output.waits_on_worker());
    output.answer(EditAnswer::Looked(Expected::Unchecked));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten), "once per Done");
    let Some(EditJob::Write { to, .. }) = output.flattened(image()) else { panic!("a write") };
    assert_eq!(to, WriteTo::Replace { target: path(), expected: Some(Expected::Unchecked) });
    output.answer(EditAnswer::Written(Err(WriteFailure::Refused(Mismatch::Unchecked))));
    output.picked(Ok(None));
    assert!(!output.busy(), "a dialog closed with no name ends it");
    output.ask(REPLACE);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Look(path())), "the next Done reads it again");
    output.answer(EditAnswer::Looked(known(5)));
    assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
}

#[test]
fn every_failure_ends_the_output_with_its_line() {
    let png: Arc<[u8]> = Arc::from(&b"png"[..]);
    let not_saved = [
        (EditAnswer::Written(Err(WriteFailure::Save(SaveFailure::NoSpace))), Why::NoSpace),
        (EditAnswer::Written(Err(WriteFailure::Replace(ReplaceRefused::InUse))), Why::InUse),
        (EditAnswer::Written(Err(WriteFailure::Replace(ReplaceRefused::Failed { hresult: 5 }))), Why::Refused),
        (EditAnswer::Written(Err(WriteFailure::Save(SaveFailure::NamesTaken))), Why::Names),
        (EditAnswer::Written(Err(WriteFailure::NotEncoded("no codec".to_owned()))), Why::NotEncoded),
        (EditAnswer::Failed, Why::Stopped),
    ];
    for (answer, why) in not_saved {
        let mut output = saved(known(5));
        job_of(&mut output, REPLACE);
        assert_eq!(output.answer(answer), Effect::Say(Line::NotSaved(why)));
        assert!(!output.busy(), "{why:?}");
    }
    let mut copy = output(true);
    job_of(&mut copy, Ask::Copy);
    assert_eq!(copy.answer(EditAnswer::Encoded(Err("no codec".to_owned()))), Effect::Say(Line::NotCopied(Why::NotEncoded)));
    for (failure, why) in [(CopyFailure::Busy, Why::ClipboardBusy), (CopyFailure::Failed(5), Why::Clipboard)] {
        job_of(&mut copy, Ask::Copy);
        copy.answer(EditAnswer::Encoded(Ok(Arc::clone(&png))));
        assert_eq!(copy.copied(Err(failure)), Effect::Say(Line::NotCopied(why)));
        assert!(!copy.busy());
    }
    let mut dialog = saved(known(5));
    dialog.ask(Ask::SaveAs);
    dialog.picking();
    assert_eq!(dialog.picked(Err("refused".to_owned())), Effect::Say(Line::NotSaved(Why::Dialog)));
    dialog.ask(Ask::SaveAs);
    assert_eq!(dialog.fail(Why::DialogOpen), Effect::Say(Line::NotSaved(Why::DialogOpen)));
    let mut drawing = output(false);
    drawing.reach(CAPTURE, None);
    drawing.ask(REPLACE);
    drawing.decide(true, EDITED);
    assert_eq!(drawing.fail(Why::NotDrawn), Effect::Say(Line::NotCopied(Why::NotDrawn)), "saving off copies");
    assert!(!dialog.busy() && !drawing.busy());
}

#[test]
fn a_read_lost_with_the_worker_counts_as_not_saved_and_ends_the_output() {
    let mut output = output(true);
    output.reach(CAPTURE, Some(path()));
    output.ask(REPLACE);
    assert!(output.waits_on_worker());
    assert_eq!(output.lost(), Effect::Say(Line::NotSaved(Why::Stopped)));
    assert!(!output.busy() && !output.waits_on_worker());
    output.ask(REPLACE);
    assert_eq!(output.decide(true, EDITED), Some(Decision::Pick { reason: Some(Mismatch::NoFile), folder: None }));
    let mut idle = self::output(true);
    idle.reach(CAPTURE, Some(path()));
    assert_eq!(idle.lost(), Effect::Quiet, "no output under way, nothing to say");
}

#[test]
fn a_reopened_capture_s_entry_follows_only_its_done_never_a_copy() {
    let kept = |reopened: bool, ask: Ask| {
        let facts = Facts { capture: CAPTURE, saving: false, stem: "shot".to_owned(), history: history(), reopened };
        let mut output = EditorOutput::new(3, facts);
        output.reach(CAPTURE, None);
        assert!(output.ask(ask));
        assert_eq!(output.decide(true, EDITED), Some(Decision::Flatten));
        assert!(output.flattened(image()).is_some(), "to the clipboard");
        output.copying().expect("the image").1
    };
    assert_eq!(kept(true, Ask::Copy), None, "a reopened entry is left as it was");
    assert_eq!(kept(true, REPLACE), history(), "Done asked for it");
    assert_eq!(kept(false, Ask::Copy), history(), "a fresh capture's entry follows its copy");
}
