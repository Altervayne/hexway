//! What the players hand the editors. One signal says some player put a
//! frame or a state in its slot; every editor with a player takes its newest
//! frame as the base its document draws over, follows where the player is
//! (the playhead, playing, muted) and draws again only when something moved.
//! A recording still waiting on its player is moved on first, and a player
//! that failed or broke off in an open window is started again at the
//! playhead, the status bar saying so. The pointer's answers of the window
//! that says a recording cannot be edited are carried out here too.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::start_runs::folder_request;
use super::super::EditorInstance;
use super::editing::VideoEditing;
use super::player::{PlayerFrame, PlayerState};
use crate::platform::{LaunchRequest, WindowHandle};
use crate::ui::copy::VIDEO_PLAYER_AGAIN;
use crate::ui::{CannotEditAct, EditorOutcome};

/// Where the recording is by what the player last put out: where its clock
/// was when it showed `frame`, else where the clock is. Not the frame's own
/// start: a sample can span several ticks, so the frame an exact seek to a
/// removed span's end shows can start inside that span, and following it
/// would send the play back to the end of the span again and again.
fn shown_at(frame: Option<&PlayerFrame>, state: &PlayerState) -> u64 {
    frame.map_or(state.position_ms, |frame| frame.clock_ms).max(0.0) as u64
}

impl AppState {
    /// A player has something new: move the openings on, start again the
    /// players that stopped, then give each editor the frame and the state
    /// its player holds.
    pub(in crate::app::state) fn on_player_frame_ready(&mut self) {
        self.advance_video_opens();
        let stopped: Vec<u32> = self.snap_editors.open.iter().filter(|editor| editor.video.as_ref().is_some_and(VideoEditing::needs_restart)).map(|editor| editor.serial).collect();
        stopped.into_iter().for_each(|serial| self.restart_video_player(serial));
        if self.render_device_lost {
            return;
        }
        let mut failure = None;
        for editor in &mut self.snap_editors.open {
            let Some(player) = editor.video.as_ref().and_then(|video| video.player.as_ref()) else {
                continue;
            };
            let (frame, state) = (player.take_frame(), player.state());
            let position = shown_at(frame.as_ref(), &state);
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

    /// Start the player of editor `serial` again at the playhead; the status
    /// bar says so once one started.
    pub(super) fn restart_video_player(&mut self, serial: u32) {
        let (line, poster) = (self.catalog().text(VIDEO_PLAYER_AGAIN).to_owned(), self.host.handle().worker_poster());
        let Some(editor) = self.snap_editors.open.iter_mut().find(|editor| editor.serial == serial) else {
            return;
        };
        let at = editor.view.playhead_ms().unwrap_or(0);
        if editor.video.as_mut().is_some_and(|video| video.reopen(poster, at)) {
            editor.view.set_outcome(Some((line, true)));
            editor.handle.invalidate_all();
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::player::{PlayerFrame, PlayerState};
    use super::shown_at;
    use crate::config::EditorState;
    use crate::platform::ImagePixels;
    use crate::screen_tools::Document;
    use crate::ui::{EditorView, VideoAsk, VideoView};

    /// The view takes a frame the playing player put out, showing from
    /// `time_ms` with its clock at `clock_ms`, as a frame signal does; what it
    /// asks of the player then.
    fn take(view: &mut EditorView, document: &Document, (time_ms, clock_ms): (f64, f64)) -> Vec<VideoAsk> {
        let frame = PlayerFrame { pixels: ImagePixels::new(1, 1, vec![0; 4]).expect("a pixel"), time_ms, clock_ms };
        let state = PlayerState { playing: true, ..PlayerState::default() };
        view.set_playback((shown_at(Some(&frame), &state), state.playing, state.muted), None);
        view.follow_gaps(document);
        view.take_video_asks()
    }

    #[test]
    fn a_play_goes_on_past_every_removed_span_even_when_the_frame_at_its_end_starts_inside_it() {
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        let mut document = Document::new_video(1920, 1080, 10_000).expect("a video");
        // The samples showing 1 133 and 2 066, the spans' ends, span several
        // ticks and start at 1 100 and 2 033, inside the spans.
        for (from, to) in [(1_000, 1_133), (2_000, 2_066), (9_000, 10_000)] {
            document.cut(from, to).expect("a cut");
        }
        let seek = |ms| vec![VideoAsk::Seek { ms, exact: true }];
        assert_eq!(take(&mut view, &document, (1_000.0, 1_001.0)), seek(1_133), "the play reaches the first span");
        assert!(take(&mut view, &document, (1_100.0, 1_133.2)).is_empty(), "the frame showing its end is followed, not sought again");
        assert!(take(&mut view, &document, (1_133.3, 1_150.0)).is_empty());
        assert_eq!(take(&mut view, &document, (2_000.0, 2_002.0)), seek(2_066), "the next span");
        assert!(take(&mut view, &document, (2_033.3, 2_066.1)).is_empty());
        assert!(take(&mut view, &document, (2_066.7, 2_080.0)).is_empty());
        assert_eq!(view.playhead_ms(), Some(2_080), "it plays on");
        let tail = [VideoAsk::Pause, VideoAsk::Seek { ms: 8_999, exact: true }];
        assert_eq!(take(&mut view, &document, (9_000.0, 9_003.0)), tail, "nothing kept after the last span");
    }
}
