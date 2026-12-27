//! The running of an Edit on a saved still (`history_edit` holds its rules):
//! the request is checked against the editors open, the still is handed to
//! the reader, and each answer opens an editor on the screen the person acted
//! on. A request that cannot go on, the reader failing or ending included,
//! says so on the chip's line, never silently; the chip an Edit came from
//! goes only once the editor is open. A recording's Edit opens the video
//! editor on the screen the same way, once its player has a first frame.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::AppState;
use super::history_edit::{EditFailure, EditRequest, Reading, Step, answer_step, edit_refusal};
use super::settings_lifecycle::bring_forward;
use super::snap_editor::{EditorCapture, VideoRequest};
use crate::app::module_history::{CopyJob, CopyRead, StillReader};
use crate::platform::{ImagePixels, Monitor, ScreenRectangle, SystemEvent, enumerate_monitors};
use crate::ui::copy::SNAP_FILE_SCREENSHOT;

impl AppState {
    /// Edit the still of the history row under `key`: its editor comes
    /// forward when it is open, else the still is read and one opens.
    pub(in crate::app::state) fn edit_history_entry(&mut self, key: u64) {
        if let Some(target) = self.history_video_target(key) {
            return self.edit_recording(VideoRequest { path: target.path, history: Some(target.id), near: None, from_chip: false });
        }
        let Some(target) = self.history_edit_target(key) else {
            return;
        };
        let saved = target.saved.then(|| target.path.clone());
        let request = EditRequest { id: Some(target.id), path: target.path, saved, near: None, pixels: target.pixels, from_chip: false };
        self.edit_still(request);
    }

    /// Edit the recording `request` names, on the screen the person acted
    /// on: its editor comes forward when it is open, else one opens once
    /// its player has a first frame.
    pub(in crate::app::state) fn edit_recording(&mut self, request: VideoRequest) {
        if self.refuses_editor() {
            return;
        }
        match self.edit_monitor(request.near) {
            Some(screen) => self.open_video_editor(request, (screen.work_area, screen.dpi)),
            None => self.say_edit_failed(EditFailure::NotRead, request.near),
        }
    }

    /// Edit the still `request` names.
    pub(in crate::app::state) fn edit_still(&mut self, request: EditRequest) {
        if self.refuses_editor() {
            return;
        }
        if let Some(id) = &request.id {
            if let Some(window) = self.entry_edits.editor_of(id, &self.snap_editors) {
                bring_forward(window);
                return self.edit_done(request.from_chip);
            }
            if self.entry_edits.reading.iter().any(|reading| reading.request.id.as_ref() == Some(id)) {
                return;
            }
        }
        if let Some(failure) = edit_refusal(&mut self.snap_editors.ledger(), request.pixels) {
            return self.say_edit_failed(failure, request.near);
        }
        // A reader that ended answers nothing more: what waited on it is let go.
        if self.entry_edits.reader.as_ref().is_some_and(StillReader::has_ended) {
            self.entry_edits.reader = None;
            self.entry_edits.reading.clear();
        }
        if self.entry_edits.reader.is_none() {
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: an image for the editor could not be reported: {error}");
                }
            };
            match StillReader::spawn(notify) {
                Ok(worker) => self.entry_edits.reader = Some(worker),
                Err(error) => {
                    eprintln!("hexway: {error}; images cannot be read for the editor");
                    return self.say_edit_failed(EditFailure::NotRead, request.near);
                }
            }
        }
        let key = self.entry_edits.next_key;
        self.entry_edits.next_key += 1;
        if self.entry_edits.reader.as_ref().is_some_and(|reader| reader.ask(key, request.path.clone(), CopyJob::Still)) {
            self.entry_edits.reading.push(Reading { key, request });
            return;
        }
        eprintln!("hexway: the image reader stopped, so the editor did not open");
        self.entry_edits.reader = None;
        self.entry_edits.reading.clear();
        self.say_edit_failed(EditFailure::NotRead, request.near);
    }

    /// Open an editor on each still the reader gave back; stills waiting on
    /// a reader that ended are let go, each said.
    pub(in crate::app::state) fn drain_entry_edits(&mut self) {
        let answers = self.entry_edits.reader.as_ref().map(StillReader::answers).unwrap_or_default();
        for (key, answer) in answers {
            let at = self.entry_edits.reading.iter().position(|reading| reading.key == key);
            let held = at.and_then(|at| self.entry_edits.reading[at].request.id.as_ref()).and_then(|id| self.entry_edits.editor_of(id, &self.snap_editors));
            let near = at.and_then(|at| self.entry_edits.reading[at].request.near);
            let screen = self.edit_monitor(near);
            let still = match answer {
                Some(CopyRead::Still(still)) => Some(still),
                _ => None,
            };
            match answer_step(at.is_some(), still.is_some(), held.is_some(), screen.is_some()) {
                Step::Ignore => {}
                Step::Fail => {
                    eprintln!("hexway: the still could not be read, so the editor did not open");
                    if let Some(at) = at {
                        let request = self.entry_edits.reading.remove(at).request;
                        self.say_edit_failed(EditFailure::NotRead, request.near);
                    }
                }
                Step::Forward => {
                    let reading = self.entry_edits.reading.remove(at.unwrap_or_default());
                    held.into_iter().for_each(bring_forward);
                    self.edit_done(reading.request.from_chip);
                }
                Step::Open => {
                    let (Some(still), Some(screen), Some(at)) = (still, screen, at) else {
                        continue;
                    };
                    let request = self.entry_edits.reading.remove(at).request;
                    self.open_read_still(request, still.pixels, (screen.work_area, screen.dpi));
                }
            }
        }
        let ended = self.entry_edits.reader.as_ref().is_some_and(StillReader::has_ended);
        if ended && !self.entry_edits.reading.is_empty() {
            eprintln!("hexway: the image reader ended, so the editors waiting on it did not open");
            self.entry_edits.reader = None;
            let lost = std::mem::take(&mut self.entry_edits.reading);
            lost.into_iter().for_each(|reading| self.say_edit_failed(EditFailure::NotRead, reading.request.near));
        }
    }

    /// Open the editor on `image`, read for `request`, centred in a work
    /// area of a screen of the given scale.
    fn open_read_still(&mut self, request: EditRequest, image: ImagePixels, screen: (ScreenRectangle, u32)) {
        let stem = match request.saved.as_deref().and_then(Path::file_stem) {
            Some(stem) => stem.to_string_lossy().into_owned(),
            None => self.catalog().text(SNAP_FILE_SCREENSHOT).to_owned(),
        };
        let serial = self.entry_edits.take_capture();
        // An Edit from the history opens a capture of an earlier day; the chip's is the one just taken.
        let reopened = !request.from_chip;
        let capture = EditorCapture { image, saving: request.saved.is_some(), serial, stem, history: request.id, reopened };
        if self.open_editor_on_still(screen, capture, request.saved) {
            self.edit_done(request.from_chip);
        } else {
            self.say_edit_failed(EditFailure::NotRead, request.near);
        }
    }

    /// An Edit reached its editor: the chip it came from, if it did, goes.
    fn edit_done(&mut self, from_chip: bool) {
        if from_chip {
            self.close_chip_for_edit();
        }
    }

    /// Say on the chip why an Edit did not open an editor.
    fn say_edit_failed(&mut self, failure: EditFailure, near: Option<ScreenRectangle>) {
        let screen = self.edit_monitor(near).map(|monitor| monitor.bounds);
        self.say_edit_line(failure, screen);
    }

    /// The screen an editor opens on: the one whose bounds are `near`, else
    /// the history window's, else the primary.
    fn edit_monitor(&self, near: Option<ScreenRectangle>) -> Option<Monitor> {
        let monitors = enumerate_monitors().unwrap_or_default();
        let window = self.settings_app.modules_window.as_ref().and_then(|instance| instance.handle.monitor_device_name());
        let chosen = near
            .and_then(|bounds| monitors.iter().find(|monitor| monitor.bounds == bounds))
            .or_else(|| window.and_then(|name| monitors.iter().find(|monitor| name.eq_ignore_ascii_case(&monitor.device_name))))
            .or_else(|| monitors.iter().find(|monitor| monitor.is_primary))
            .or(monitors.first());
        chosen.cloned()
    }
}
