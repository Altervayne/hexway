//! What an editor makes of its document. Copy puts the flattened image on
//! the clipboard and the window stays; Save as... asks where in the Save
//! dialog, then writes there; Done replaces the capture's file, or with Keep
//! both writes the edited image beside it under a new name, then closes the
//! window; with saving off Done keeps the edited image as the one the
//! history holds, through the history's writer, then updates the clipboard.
//! Done replaces only while the capture's file is still the one last read or
//! written (path, size, last write and id), else it asks with Save as, the
//! dialog's title saying why (`outside`). An editor runs one output at a
//! time, showing it busy and taking no press or key until it ends; Done
//! waits for the capture's own save and history note (`plan`). What each
//! answer comes to is an effect carried out here (`drive`), and what an
//! output came to is said in the status bar (`line`). Nothing of the
//! capture is held for the editor: its own save goes ahead as ever. The
//! capture's history entry follows what Done writes (`noting`), and the
//! clipboard follows the document while it still holds the editor's image
//! (`follow`).

// Submodules.
mod drive;
#[cfg(test)]
mod drive_tests;
mod flatten_step;
mod follow;
mod follow_flight;
mod follow_land;
mod follow_state;
#[cfg(test)]
mod follow_tests;
mod line;
mod noting;
mod outside;
mod plan;

// -- Std Imports --
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::edit_worker::{EditJob, EditOutcome, EditRequest, EditWorker};
use super::history::NewEntry;
use super::{EditorInstance, SnapEditors};
use crate::locale::TemplateKey;
use crate::platform::{ImagePixels, SystemCommand, WindowHandle};
use crate::ui::EditorOutcome;
use drive::Effect;
use follow_flight::Flight;
use follow_state::{ClipboardFollow, Shown};
use noting::Kept;
use outside::Outside;
use plan::{Ask, Decision, EditorOutput};

pub(super) use plan::Facts;

const EDITED_NAME: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_name", ["stem"]);

/// The editors' outputs: the worker, started on first use, each editor's
/// output and clipboard, its follows and Done's image as it closes, the new
/// entries under way, and what the clipboard and the Save dialog answered.
#[derive(Default)]
pub(super) struct EditorOutputs {
    worker: Option<EditWorker>,
    each: Vec<EditorOutput>,
    follows: Vec<ClipboardFollow>,
    flights: Vec<Flight>,
    closed: Vec<(u32, ImagePixels, Shown)>,
    beside: Vec<(u32, NewEntry, (u32, u32))>,
    outside: Rc<RefCell<Vec<(u32, Outside)>>>,
}

impl EditorOutputs {
    fn find_mut(&mut self, editor: u32) -> Option<&mut EditorOutput> {
        self.each.iter_mut().find(|output| output.editor == editor)
    }

    /// Whether editor `editor` has an output under way.
    fn busy(&self, editor: u32) -> bool {
        self.each.iter().any(|output| output.editor == editor && output.busy())
    }

    /// What editor `editor`'s output makes of `step`, or nothing when the
    /// editor is gone.
    fn step(&mut self, editor: u32, step: impl FnOnce(&mut EditorOutput) -> Effect) -> Effect {
        self.find_mut(editor).map_or(Effect::Quiet, step)
    }
}

impl SnapEditors {
    fn editor_mut(&mut self, serial: u32) -> Option<&mut EditorInstance> {
        self.open.iter_mut().find(|editor| editor.serial == serial)
    }

    /// Whether the editor on `window` has an output under way.
    pub(super) fn holds_output(&self, window: WindowHandle) -> bool {
        self.find(window).is_some_and(|editor| self.outputs.busy(editor.serial))
    }
}

impl AppState {
    /// Follow editor `editor`'s capture, still `facts.capture`, to its output.
    pub(super) fn follow_editor_output(&mut self, editor: u32, facts: Facts) {
        let shown = self.snap_editors.open.iter().find(|instance| instance.serial == editor).map(|instance| Shown::of(&instance.document));
        let outputs = &mut self.snap_editors.outputs;
        outputs.follows.extend(shown.map(|shown| ClipboardFollow::new(editor, shown)));
        outputs.each.push(EditorOutput::new(editor, facts));
    }

    /// Still `serial`'s own save and history note have answered: saved at
    /// `saved`, or not saved. An editor on it reads what its file is now.
    pub(in crate::app::state) fn editor_capture_reached(&mut self, serial: u64, saved: Option<PathBuf>) {
        let Some((editor, look)) = self.snap_editors.outputs.each.iter_mut().find_map(|output| output.reach(serial, saved.clone())) else {
            return;
        };
        match look {
            Some(path) => self.ask_snap_edit(editor, EditJob::Look(path)),
            None => self.advance_editor_output(editor),
        }
        self.show_editor_busy();
    }

    /// The snap output worker ended: no capture's answers will come, so an
    /// editor still waiting for its capture's goes on as if it was not saved.
    pub(in crate::app::state) fn editor_captures_lost(&mut self) {
        let lost: Vec<u32> = self.snap_editors.outputs.each.iter_mut().filter_map(EditorOutput::capture_lost).collect();
        lost.into_iter().for_each(|editor| self.advance_editor_output(editor));
        self.show_editor_busy();
    }

    /// What a press or a key on the editor `window` asked: Copy, Save as or
    /// Done start an output, unless one is under way.
    pub(super) fn ask_editor_output(&mut self, window: WindowHandle, outcome: EditorOutcome) {
        self.see_editor_document(window);
        let ask = match outcome {
            EditorOutcome::Copy => Ask::Copy,
            EditorOutcome::SaveAs => Ask::SaveAs,
            EditorOutcome::Done(choice) => Ask::Done(choice),
            _ => return,
        };
        let Some(serial) = self.snap_editors.find(window).map(|editor| editor.serial) else {
            return;
        };
        if self.snap_editors.outputs.find_mut(serial).is_some_and(|output| output.ask(ask)) {
            self.say_outcome(serial, None);
            self.advance_editor_output(serial);
            self.show_editor_busy();
        }
    }

    /// Hand `job` to the `snap-edit` worker; a job it cannot take is lost to
    /// editor `editor`'s output.
    fn ask_snap_edit(&mut self, editor: u32, job: EditJob) {
        let entry = self.entry_edit(editor, &job);
        if !self.request_snap_edit(EditRequest { editor, job, entry }) {
            let effect = self.snap_editors.outputs.step(editor, EditorOutput::lost);
            self.carry_out(editor, effect);
        }
    }

    /// Hand `request` to the `snap-edit` worker, started on first use.
    /// Returns whether it took it.
    fn request_snap_edit(&mut self, request: EditRequest) -> bool {
        let outputs = &mut self.snap_editors.outputs;
        if outputs.worker.is_none() {
            match EditWorker::spawn(self.host.handle().worker_poster()) {
                Ok(worker) => outputs.worker = Some(worker),
                Err(error) => eprintln!("hexway: {error}"),
            }
        }
        let taken = outputs.worker.as_ref().is_some_and(|worker| worker.request(request));
        if !taken {
            eprintln!("hexway: the snap-edit worker stopped, so a job for the editor was not done");
            outputs.worker = None;
        }
        taken
    }

    /// Take what the worker, the clipboard and the Save dialog answered,
    /// and move each editor's output on by one step: a large flatten draws
    /// one tile per call, asking for the next. A worker that ended loses
    /// what it had, after its last answers.
    pub(in crate::app::state) fn drain_snap_edits(&mut self) {
        let open: Vec<u32> = self.snap_editors.open.iter().map(|editor| editor.serial).collect();
        self.snap_editors.outputs.each.retain(|output| open.contains(&output.editor));
        self.snap_editors.outputs.follows.retain(|follow| open.contains(&follow.editor));
        self.snap_editors.outputs.closed.retain(|(editor, _, _)| open.contains(editor));
        self.snap_editors.outputs.flights.retain(|flight| !flight.flattening() || open.contains(&flight.editor));
        let ended = self.snap_editors.outputs.worker.as_ref().is_some_and(EditWorker::has_ended);
        let answered = self.snap_editors.outputs.worker.as_ref().map(EditWorker::answered).unwrap_or_default();
        for EditOutcome { editor, answer } in answered {
            let Some(answer) = self.edit_answered(editor, answer) else {
                continue;
            };
            let effect = self.snap_editors.outputs.step(editor, |output| output.answer(answer));
            self.carry_out(editor, effect);
        }
        if ended {
            eprintln!("hexway: the snap-edit worker ended, so what it had of the editors' output is lost");
            let outputs = &mut self.snap_editors.outputs;
            outputs.worker = None;
            let waiting: Vec<u32> = outputs.each.iter().filter(|output| output.waits_on_worker()).map(|output| output.editor).collect();
            for editor in waiting {
                let effect = self.snap_editors.outputs.step(editor, EditorOutput::lost);
                self.carry_out(editor, effect);
            }
            self.follows_lost();
        }
        let outside = std::mem::take(&mut *self.snap_editors.outputs.outside.borrow_mut());
        for (editor, answer) in outside {
            let effect = match answer {
                Outside::Picked(picked) => self.snap_editors.outputs.step(editor, |output| output.picked(picked)),
                Outside::Copied(copied) => self.snap_editors.outputs.step(editor, |output| output.copied(copied)),
                Outside::Followed(copy, shown) => self.follow_copied(editor, copy, shown),
                Outside::Landed(copy, shown) => self.follow_landed(editor, copy, shown),
                Outside::Kept(kept) => self.keep_followed(editor, kept),
            };
            self.carry_out(editor, effect);
        }
        let busy: Vec<u32> = self.snap_editors.outputs.each.iter().filter(|output| output.busy()).map(|output| output.editor).collect();
        busy.into_iter().for_each(|editor| self.advance_editor_output(editor));
        self.run_clipboard_follows();
        self.show_editor_busy();
    }

    /// Carry out what editor `editor`'s output came to. An output to move
    /// on is moved by the drain, which takes every busy one after the answers.
    fn carry_out(&mut self, editor: u32, effect: Effect) {
        match effect {
            Effect::Advance | Effect::Quiet => {}
            Effect::Job(job) => self.ask_snap_edit(editor, job),
            Effect::Copy { image, png, keep } => {
                let entry = keep.and_then(|_| self.kept_follow(editor));
                let kept = entry.map(|entry| Kept { entry, image: image.clone(), png: Arc::clone(&png) });
                self.copy_edited(editor, image, png, kept);
            }
            Effect::Close => {
                let done = self.snap_editors.outputs.find_mut(editor).and_then(|output| output.done.take());
                if let Some(instance) = self.snap_editors.editor_mut(editor) {
                    instance.document.mark_saved();
                    instance.handle.post_system_command(SystemCommand::Close);
                    let shown = Shown::of(&instance.document);
                    self.snap_editors.outputs.closed.extend(done.map(|image| (editor, image, shown)));
                }
            }
            Effect::Say(line) => {
                let words = line.words(self.catalog());
                self.say_outcome(editor, Some(words));
            }
        }
    }

    /// Editor `editor`'s status bar says `outcome`, or nothing.
    fn say_outcome(&mut self, editor: u32, outcome: Option<(String, bool)>) {
        if let Some(instance) = self.snap_editors.editor_mut(editor) {
            if instance.view.set_outcome(outcome) {
                instance.handle.invalidate_all();
            }
        }
    }

    /// Move editor `editor`'s output on: decide it once the capture has
    /// answered, open the Save dialog, or draw the next part of its flatten.
    fn advance_editor_output(&mut self, editor: u32) {
        let Some(instance) = self.snap_editors.open.iter().find(|instance| instance.serial == editor) else {
            return;
        };
        let (dirty, area, window) = (instance.document.is_dirty(), instance.document.output_area(), instance.handle);
        let Some(stem) = self.snap_editors.outputs.find_mut(editor).map(|output| output.stem().to_owned()) else {
            return;
        };
        let edited = self.catalog().fill(EDITED_NAME, [stem.as_str()]);
        let Some(output) = self.snap_editors.outputs.find_mut(editor) else {
            return;
        };
        match output.decide(dirty, &edited) {
            Some(Decision::Close) => {
                output.end();
                window.post_system_command(SystemCommand::Close);
            }
            Some(Decision::Look(path)) => self.ask_snap_edit(editor, EditJob::Look(path)),
            Some(Decision::Pick { reason, folder }) => self.pick_edited_path(editor, (reason, folder), &edited),
            Some(Decision::Flatten) => output.start_flatten(area),
            Some(Decision::Job(job)) => self.ask_snap_edit(editor, job),
            None => {}
        }
        self.step_flatten(editor);
    }

    /// Each editor shows whether an output is under way.
    fn show_editor_busy(&mut self) {
        let SnapEditors { open, outputs, .. } = &mut self.snap_editors;
        for editor in open.iter_mut() {
            if editor.view.set_busy(outputs.busy(editor.serial)) {
                editor.handle.invalidate_all();
            }
        }
    }
}
