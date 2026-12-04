//! Opening the video editor on a recording. The player starts on its own
//! thread and the editor waits for it: its first frame and what the
//! recording says of itself decide the next step, in `open_step`. A picture
//! of another shape than the recording's (the first guess at the size) is
//! asked again at the size the window will draw it at, once; a recording the
//! player could not open, or that has no picture or no time, opens the window
//! that says it cannot be edited instead (`open_window`). One window holds a
//! recording at a time: a second Edit of it brings that window forward.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::settings_lifecycle::bring_forward;
use super::player::{Player, PlayerCommand, PlayerFrame};
use crate::config::module_history::EntryId;
use crate::platform::{ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalSize};
use crate::ui::{open_picture, open_size_video};

/// The size the player first decodes at, before the recording says its own.
const FIRST_GUESS: (u32, u32) = (640, 360);

/// A recording to edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct VideoRequest {
    pub(in crate::app::state) path: PathBuf,
    /// Its history entry, when it has one.
    pub(in crate::app::state) history: Option<EntryId>,
    /// The screen to open on, by its bounds.
    pub(in crate::app::state) near: Option<ScreenRectangle>,
    /// Asked from Hexsnap's chip, which goes once the window is open.
    pub(in crate::app::state) from_chip: bool,
}

/// A recording waiting on its player: the request, the screen it opens on
/// (the work area and its scale), the newest frame the player gave and
/// whether the size was asked again.
pub(super) struct Opening {
    pub(super) request: VideoRequest,
    pub(super) player: Player,
    pub(super) screen: (ScreenRectangle, u32),
    pub(super) frame: Option<PlayerFrame>,
    resized: bool,
}

/// The recordings waiting on their players.
#[derive(Default)]
pub(in crate::app::state) struct VideoOpens {
    waiting: Vec<Opening>,
}

impl VideoOpens {
    /// Whether `path` is already waiting.
    fn holds(&self, path: &PathBuf) -> bool {
        self.waiting.iter().any(|opening| opening.request.path == *path)
    }
}

/// What a waiting recording does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenStep {
    /// The player has not said enough yet.
    Wait,
    /// The frame is not the picture's shape: ask for a size to fit.
    Resize,
    Open,
    CannotEdit,
}

/// The next step for a recording whose player `failed` or gave `facts`
/// (width, height, length in ms) and a first frame of `frame` pixels, and
/// whether the size was asked `resized` already.
pub(super) fn open_step(failed: bool, facts: Option<(u32, u32, u64)>, frame: Option<(u32, u32)>, resized: bool) -> OpenStep {
    if failed {
        return OpenStep::CannotEdit;
    }
    let Some((width, height, duration_ms)) = facts else {
        return OpenStep::Wait;
    };
    if width == 0 || height == 0 || duration_ms == 0 {
        return OpenStep::CannotEdit;
    }
    match frame {
        None => OpenStep::Wait,
        Some(frame) if resized || has_shape(frame, (width, height)) => OpenStep::Open,
        Some(_) => OpenStep::Resize,
    }
}

/// Whether a frame of `frame` pixels has the shape of a picture of `picture`:
/// its sides were each rounded to a whole pixel, so the shapes may differ by
/// that much.
fn has_shape(frame: (u32, u32), picture: (u32, u32)) -> bool {
    let (across, down) = (u64::from(frame.0) * u64::from(picture.1), u64::from(frame.1) * u64::from(picture.0));
    across.abs_diff(down) <= 2 * u64::from(picture.0.max(picture.1))
}

/// The room a work area gives a window, in DIPs.
pub(super) fn room_of((work_area, dpi): (ScreenRectangle, u32)) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    LogicalSize { width: scale.physical_to_logical(work_area.width()), height: scale.physical_to_logical(work_area.height()) }
}

impl AppState {
    /// Edit the recording `request` names on the screen `screen`: its window
    /// comes forward when it is open, else a player starts and the window
    /// opens once the player has a first frame.
    pub(in crate::app::state) fn open_video_editor(&mut self, request: VideoRequest, screen: (ScreenRectangle, u32)) {
        if let Some(window) = self.video_editor_of(&request) {
            bring_forward(window);
            return self.video_edit_done(request.from_chip);
        }
        if self.snap_editors.video_opens.holds(&request.path) {
            return;
        }
        let poster = self.host.handle().worker_poster();
        match Player::start(request.path.clone(), FIRST_GUESS, poster) {
            Ok(player) => self.snap_editors.video_opens.waiting.push(Opening { request, player, screen, frame: None, resized: false }),
            Err(error) => {
                eprintln!("hexway: {error}; a recording cannot be played, so its window says it cannot be edited");
                self.open_cannot_edit(request, screen);
            }
        }
    }

    /// The window holding the recording `request` names, while it is open.
    fn video_editor_of(&self, request: &VideoRequest) -> Option<WindowHandle> {
        let by_entry = request.history.as_ref().and_then(|id| self.entry_edits.editor_of(id, &self.snap_editors));
        by_entry.or_else(|| {
            let held = |editor: &&super::super::EditorInstance| editor.video.as_ref().is_some_and(|video| video.path == request.path);
            self.snap_editors.open.iter().find(held).map(|editor| editor.handle)
        })
    }

    /// The recording's window is open: the chip it was asked from goes.
    pub(super) fn video_edit_done(&mut self, from_chip: bool) {
        if from_chip {
            self.close_chip_for_edit();
        }
    }

    /// Take what each waiting player has given and move the recording on: a
    /// window opens, the size is asked again, or the recording waits.
    pub(in crate::app::state) fn advance_video_opens(&mut self) {
        for mut opening in std::mem::take(&mut self.snap_editors.video_opens.waiting) {
            let state = opening.player.state();
            opening.frame = opening.player.take_frame().or(opening.frame.take());
            let facts = state.facts.map(|facts| (facts.width, facts.height, facts.duration_ms));
            let frame = opening.frame.as_ref().map(|frame| (frame.pixels.width(), frame.pixels.height()));
            match open_step(state.failure.is_some(), facts, frame, opening.resized) {
                OpenStep::Wait => self.snap_editors.video_opens.waiting.push(opening),
                OpenStep::Resize => {
                    let (width, height, _) = facts.unwrap_or_default();
                    let window = open_size_video((width, height), opening.screen.1, room_of(opening.screen));
                    let (across, down) = open_picture((width, height), opening.screen.1, window);
                    opening.resized = opening.player.send(PlayerCommand::Size(across, down));
                    opening.frame = None;
                    self.snap_editors.video_opens.waiting.push(opening);
                }
                OpenStep::Open => self.open_video_window(opening),
                OpenStep::CannotEdit => self.open_cannot_edit(opening.request, opening.screen),
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpenStep, has_shape, open_step};

    #[test]
    fn a_player_that_failed_or_a_recording_with_no_picture_or_no_time_cannot_be_edited() {
        assert_eq!(open_step(true, Some((1920, 1080, 5_000)), Some((640, 360)), false), OpenStep::CannotEdit);
        assert_eq!(open_step(false, Some((0, 1080, 5_000)), Some((640, 360)), false), OpenStep::CannotEdit);
        assert_eq!(open_step(false, Some((1920, 0, 5_000)), None, false), OpenStep::CannotEdit);
        assert_eq!(open_step(false, Some((1920, 1080, 0)), Some((640, 360)), false), OpenStep::CannotEdit);
    }

    #[test]
    fn the_editor_waits_for_the_recording_s_facts_and_a_first_frame() {
        assert_eq!(open_step(false, None, None, false), OpenStep::Wait);
        assert_eq!(open_step(false, None, Some((640, 360)), false), OpenStep::Wait, "a frame the recording has not described");
        assert_eq!(open_step(false, Some((1920, 1080, 5_000)), None, false), OpenStep::Wait);
    }

    #[test]
    fn a_frame_of_the_pictures_shape_opens_and_one_of_another_is_asked_again_once() {
        assert_eq!(open_step(false, Some((1920, 1080, 5_000)), Some((640, 360)), false), OpenStep::Open);
        assert_eq!(open_step(false, Some((1080, 1920, 5_000)), Some((640, 360)), false), OpenStep::Resize, "a vertical clip at the guess");
        assert_eq!(open_step(false, Some((1080, 1920, 5_000)), Some((640, 360)), true), OpenStep::Open, "asked once already: it opens as it is");
    }

    #[test]
    fn a_frame_sides_rounded_to_even_still_has_the_pictures_shape() {
        assert!(has_shape((1328, 746), (1920, 1080)));
        assert!(has_shape((640, 360), (1914, 1074)), "a recording whose own sides are not 16:9 exactly");
        assert!(has_shape((2, 2), (2, 2)));
        assert!(!has_shape((640, 360), (1080, 1920)));
        assert!(!has_shape((640, 480), (1920, 1080)));
    }
}
