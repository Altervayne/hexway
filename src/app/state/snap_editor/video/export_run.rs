//! Done, Save as... and Retry on a recording: an export of the editor's
//! document. Done keeps both or replaces, as its menu chose; Save as asks for
//! a place first. Each starts only while no recording runs (it holds the
//! encoder) and the window's player is on the recording (one gone is started
//! again first), with Replace only while the recording is still the file the
//! window opened, and runs on a thread of its own while the window sits under
//! the scrim. Its percent redraws the status bar only when it changes. What
//! the window answers meanwhile is `export_input`, and what the export came
//! to is `export_land`.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::start_runs::folder_request;
use super::super::EditorInstance;
use super::super::edit_worker::{Expected, check};
use super::export_land::{NOT_SAVED, Line};
use super::export_request::{Wanted, drive_of, request_of};
use super::export_worker::{ExportJob, ExportOutcome};
use super::history::RecordingFollow;
use super::output::{OutputFailure, WHY_DIALOG, WHY_DIALOG_OPEN};
use super::player::{Player, PlayerCommand};
use crate::config::module_history::{EntryId, HistoryModule};
use crate::config::EditorDone;
use crate::locale::{TemplateKey, TextKey};
use crate::platform::WindowHandle;
use crate::ui::{EditorOutcome, ExportAct};

const EDITED_NAME: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_name", ["stem"]);

/// An export under way.
struct Running {
    job: ExportJob,
    /// The percent the status bar shows.
    shown: u32,
    wanted: Wanted,
    /// The drive it writes to, for the line that says it had no room.
    drive: String,
}

/// What a window holds of its exports.
pub(super) struct Exports {
    running: Option<Running>,
    /// What Retry runs again.
    retry: Option<Wanted>,
    /// The file the last export wrote beside the recording, for Show in
    /// folder.
    pub(super) saved: Option<PathBuf>,
    /// The recording's file as it was when the window opened.
    pub(super) known: Expected,
    /// The recording's own history entry, when it has one.
    pub(super) history: Option<EntryId>,
}

impl Exports {
    pub(super) fn new(history: Option<EntryId>, known: Expected) -> Exports {
        Exports { running: None, retry: None, saved: None, known, history }
    }

    pub(super) fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Stop the export under way: dropping its job cancels it and lets its
    /// thread go without waiting; the thread takes its partial away.
    pub(super) fn stop(&mut self) {
        self.running = None;
    }

    /// The export's end, once it has one: where it was asked to go and the
    /// drive it wrote to. What Retry runs again is kept.
    pub(super) fn take_ended(&mut self) -> Option<(ExportOutcome, String)> {
        let outcome = self.running.as_ref()?.job.take_outcome()?;
        let ended = self.running.take()?;
        self.retry = Some(ended.wanted);
        Some((outcome, ended.drive))
    }
}

impl EditorInstance {
    /// Replace is offered while the recording is still the file the window
    /// opened; the Done menu says why when it is not.
    pub(in crate::app::state::snap_editor) fn follow_replace_offer(&mut self) {
        let Some(video) = self.video.as_ref().filter(|video| video.player.is_some() && !video.exports.running()) else {
            return;
        };
        let offered = check(&video.path, Some(video.exports.known)).is_ok();
        if self.view.set_replace_offered(offered) {
            self.handle.invalidate_all();
        }
    }
}

impl AppState {
    /// Whether the editor `window` is over a recording.
    pub(in crate::app::state::snap_editor) fn is_video_window(&self, window: WindowHandle) -> bool {
        self.snap_editors.find(window).is_some_and(|editor| editor.video.is_some())
    }

    /// What a press or a key on the recording's window `window` asked of its
    /// output: Done keeps both or replaces, Save as asks where, and the
    /// status bar's Cancel, Retry and Show in folder act. Copy is not on a
    /// recording.
    pub(in crate::app::state::snap_editor) fn ask_video_output(&mut self, window: WindowHandle, outcome: EditorOutcome) {
        let Some(serial) = self.snap_editors.find(window).map(|editor| editor.serial) else {
            return;
        };
        match outcome {
            EditorOutcome::Done(EditorDone::Both) => self.start_video_export(serial, Wanted::Both),
            EditorOutcome::Done(EditorDone::Replace) => self.start_video_export(serial, Wanted::Replace),
            EditorOutcome::SaveAs => {
                let why = if self.runs.dialog_open.get() { WHY_DIALOG_OPEN } else { WHY_DIALOG };
                if !self.pick_video_path(serial) {
                    let line = self.not_saved_line(why);
                    self.say_video(serial, Some(line), None);
                }
            }
            EditorOutcome::Export(act) => self.act_on_export(serial, act),
            _ => {}
        }
    }

    /// Start exporting the recording of editor `serial` as `wanted`, unless
    /// a recording runs or Replace is no longer allowed; the status bar says
    /// why. A window whose player is gone starts one again first and says
    /// so, and Done can be pressed again.
    pub(in crate::app::state::snap_editor) fn start_video_export(&mut self, serial: u32, wanted: Wanted) {
        self.drop_editor_tip();
        if let Some(why) = self.video_export_refused() {
            let line = self.not_saved_line(why);
            return self.say_video(serial, Some(line), None);
        }
        let found = self.snap_editors.open.iter().find(|editor| editor.serial == serial);
        let Some(video) = found.and_then(|editor| editor.video.as_ref()).filter(|video| !video.exports.running()) else {
            return;
        };
        if !video.player_lives() {
            return self.restart_video_player(serial);
        }
        let (source, known, history) = (video.path.clone(), video.exports.known, video.exports.history.clone());
        let wanted = wanted.onto(&source);
        if wanted == Wanted::Replace && let Err(failure) = check(&source, Some(known)) {
            if let Some(editor) = self.snap_editors.open.iter_mut().find(|editor| editor.serial == serial) {
                editor.view.set_replace_offered(false);
            }
            let line = self.not_saved_line(OutputFailure::Write(failure).why());
            return self.say_video(serial, Some(line), None);
        }
        let stem = source.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let edited = self.catalog().fill(EDITED_NAME, [stem.as_str()]);
        let follow = history.zip(self.history_folder(HistoryModule::Hexsnap)).map(|(id, folder)| RecordingFollow { folder, id });
        let poster = self.host.handle().worker_poster();
        let Some(instance) = self.snap_editors.open.iter_mut().find(|editor| editor.serial == serial) else {
            return;
        };
        let Some(video) = instance.video.as_mut() else {
            return;
        };
        let release = video.player.as_ref().map(Player::release_handle);
        video.player.iter().for_each(|player| {
            player.send(PlayerCommand::Pause);
        });
        let state = (instance.document.state().clone(), instance.view.capture_scale());
        let drive = match &wanted {
            Wanted::SaveAs(target) => drive_of(target),
            Wanted::Both | Wanted::Replace => drive_of(&source),
        };
        let started = request_of(&wanted, (&source, edited), (known, follow, release), state).and_then(|request| {
            ExportJob::start(request, poster).inspect_err(|error| eprintln!("hexway: {error}; the export did not start")).ok()
        });
        match started {
            Some(job) => {
                video.exports.running = Some(Running { job, shown: 0, wanted, drive });
                instance.view.begin_export();
                instance.handle.invalidate_all();
            }
            None => self.say_failed(serial),
        }
    }

    /// Cancel stops the export, Retry runs the last again, Show in folder
    /// opens the folder of the file it wrote.
    fn act_on_export(&mut self, serial: u32, act: ExportAct) {
        let Some(video) = self.snap_editors.open.iter().find(|editor| editor.serial == serial).and_then(|editor| editor.video.as_ref()) else {
            return;
        };
        match act {
            ExportAct::Cancel => video.exports.running.iter().for_each(|running| running.job.cancel()),
            ExportAct::Retry => {
                if let Some(wanted) = video.exports.retry.clone() {
                    self.start_video_export(serial, wanted);
                }
            }
            ExportAct::ShowInFolder => {
                if let Some(path) = video.exports.saved.clone() {
                    self.request_launch("the export's folder", folder_request(path.to_string_lossy().into_owned()));
                }
            }
            ExportAct::Keep | ExportAct::Stop => {}
        }
    }

    /// Take what the exports and the Save dialogs answered: each percent
    /// that moved is drawn, each end lands, each chosen path starts its
    /// export.
    pub(in crate::app::state) fn drain_video_exports(&mut self) {
        let (mut ended, mut picked) = (Vec::new(), Vec::new());
        for editor in &mut self.snap_editors.open {
            let Some(video) = editor.video.as_mut() else {
                continue;
            };
            picked.extend(video.take_picked().map(|answer| (editor.serial, answer)));
            if let Some(end) = video.exports.take_ended() {
                ended.push((editor.serial, end));
                continue;
            }
            let Some(running) = video.exports.running.as_mut() else {
                continue;
            };
            let percent = running.job.percent();
            if percent != std::mem::replace(&mut running.shown, percent) && editor.view.set_export_percent(percent) {
                editor.handle.invalidate_all();
            }
        }
        for (serial, (outcome, drive)) in ended {
            self.land_video_export(serial, (outcome, drive));
        }
        for (serial, answer) in picked {
            match answer {
                Ok(Some(path)) => self.start_video_export(serial, Wanted::SaveAs(path)),
                Ok(None) => {}
                Err(error) => {
                    eprintln!("hexway: the Save dialog failed: {error}");
                    let line = self.not_saved_line(WHY_DIALOG);
                    self.say_video(serial, Some(line), None);
                }
            }
        }
    }

    /// Editor `serial`'s status bar says `line` (a failure when its flag is
    /// set) and keeps `tail` after it.
    pub(super) fn say_video(&mut self, serial: u32, line: Option<(String, bool)>, tail: Option<ExportAct>) {
        let Some(editor) = self.snap_editors.open.iter_mut().find(|editor| editor.serial == serial) else {
            return;
        };
        if editor.view.set_outcome(line) | editor.view.set_export_tail(tail) {
            editor.handle.invalidate_all();
        }
    }

    /// "Not saved: " and the reason `why`, as a failure.
    pub(super) fn not_saved_line(&self, why: TextKey) -> (String, bool) {
        let catalog = self.catalog();
        (catalog.fill(NOT_SAVED, [catalog.text(why)]), true)
    }

    /// Editor `serial` says its export did not start.
    fn say_failed(&mut self, serial: u32) {
        let line = Line::Failed.words(self.catalog(), "");
        self.say_video(serial, Some(line), None);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Exports;
    use crate::app::state::snap_editor::edit_worker::Expected;

    #[test]
    fn a_window_with_no_export_has_none_to_end_or_stop() {
        let mut exports = Exports::new(None, Expected::Missing);
        assert!(!exports.running() && exports.take_ended().is_none());
        exports.stop();
        assert!(!exports.running());
    }
}
