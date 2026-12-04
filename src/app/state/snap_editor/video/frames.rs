//! What the players hand the editors. One signal says some player put a
//! frame or a state in its slot; every editor with a player takes its newest
//! frame as the base its document draws over, follows where the player is
//! (the playhead, playing, muted) and draws again only when something moved.
//! A recording still waiting on its player is moved on first. The pointer's
//! answers of the window that says a recording cannot be edited are carried
//! out here too.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::start_runs::folder_request;
use super::super::EditorInstance;
use crate::platform::{LaunchRequest, WindowHandle};
use crate::ui::{CannotEditAct, EditorOutcome};

impl AppState {
    /// A player has something new: move the openings on, then give each
    /// editor the frame and the state its player holds.
    pub(in crate::app::state) fn on_player_frame_ready(&mut self) {
        self.advance_video_opens();
        if self.render_device_lost {
            return;
        }
        let mut failure = None;
        for editor in &mut self.snap_editors.open {
            let Some(player) = editor.video.as_ref().and_then(|video| video.player.as_ref()) else {
                continue;
            };
            let (frame, state) = (player.take_frame(), player.state());
            let position = frame.as_ref().map_or(state.position_ms, |frame| frame.time_ms).max(0.0) as u64;
            let mut size = None;
            if let Some(frame) = frame {
                if let Err(error) = self.render_device.upload_big_image(EditorInstance::key_of(editor.serial), &frame.pixels) {
                    failure = Some(error);
                    continue;
                }
                size = Some((frame.pixels.width(), frame.pixels.height()));
                editor.base = frame.pixels;
            }
            let moved = editor.view.set_playback((position, state.playing, state.muted), size);
            // A play that reaches a removed span goes on after it.
            let skipped = editor.view.follow_gaps(&editor.document);
            let asks = editor.view.take_video_asks();
            if !asks.is_empty() && !editor.video.as_ref().is_some_and(|video| video.carry(&asks)) {
                eprintln!("hexway: a recording's player took no command ({asks:?}): it has stopped");
            }
            if moved | skipped {
                editor.handle.invalidate_all();
            }
        }
        if let Some(error) = failure {
            self.note_render_failure("Hexsnap editor frame upload failed", &error);
        }
    }

    /// Carry out what a press in a video's window asked of the app: Open or
    /// Show in folder of the window that says the recording cannot be edited.
    pub(in crate::app::state) fn answer_video_outcome(&mut self, window: WindowHandle, outcome: EditorOutcome) {
        let EditorOutcome::CannotEdit(act) = outcome else {
            return;
        };
        let path = self.snap_editors.find(window).and_then(|editor| editor.video.as_ref()).map(|video| video.path.to_string_lossy().into_owned());
        let Some(path) = path else {
            return;
        };
        match act {
            CannotEditAct::Open => self.request_launch("the recording", LaunchRequest::open(path)),
            CannotEditAct::ShowInFolder => self.request_launch("the recording's folder", folder_request(path)),
        }
    }
}
