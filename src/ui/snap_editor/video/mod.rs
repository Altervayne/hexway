//! The video editor's part of the Hexsnap editor: what the chrome adds when
//! the document is over a recording. The 110 DIP dock under the picture
//! (`dock` lays out its transport row, drawn by `transport_draw`, with the
//! times in `readout`; the timeline under it is placed by `timeline` and drawn
//! by `timeline_draw`), the Done menu of a video (`done_menu`), the status
//! line of the cuts (`status_line`), the picture's size the player decodes at
//! (`picture`), and the window that says a recording cannot be edited
//! (`cant_edit`). The playhead, the play and mute state and the size of the
//! frame under the document come from the player, through the setters here.
//! What the person does goes the other way as asks the window carries to the
//! player: the transport's buttons and Cut (`transport`), the player's keys
//! (`keys`) and the pointer on the timeline (`dock_input`), where a drag on
//! the bar selects the range the cut's points stand for (`range`, drawn by
//! `range_draw`, with the Cut pill and the mark buttons by `cut_draw`). The rail keeps
//! Select, Text, Hide and Crop. While an export runs the window sits under the
//! scrim and the status bar shows its progress (`export_status`) or the
//! question a close asks (`export_ask`).

// Submodules.
mod cant_edit;
#[cfg(test)]
mod chip_colour_tests;
mod cut_draw;
mod dock;
mod dock_input;
mod done_menu;
#[cfg(test)]
mod draw_tests;
mod export_ask;
mod export_status;
#[cfg(test)]
mod export_tests;
mod keys;
mod picture;
mod range;
mod range_draw;
mod readout;
mod status_line;
mod timeline;
mod timeline_draw;
mod transport;
mod transport_draw;

// -- Crate Imports --
use super::EditorView;
use super::paint::BaseStill;
use crate::config::{EditorDone, EditorState, EditorTool};
use crate::render::{DocumentView, Error as RenderError, LogicalRect, RenderContext, Sampling};
use crate::screen_tools::Mark;
use dock_input::Scrub;
use std::time::{Duration, Instant};

pub use cant_edit::CannotEditAct;
pub use dock_input::ChipEnd;
pub use export_status::ExportAct;
pub use picture::open_picture;
pub use transport::VideoAsk;
pub use transport_draw::TransportPart;
pub(super) use export_status::{TAIL_LEAD, link_width};
pub(super) use status_line::cuts_line;
use export_status::ExportShown;

/// How near the player's position must come to the time the view sent it to
/// before the view follows the player again, in milliseconds: less than a
/// tick of the grid, so the frame of the step before is never taken for the
/// one asked.
const ARRIVED: u64 = 20;
/// How long the view waits for the player to come near the time it was sent
/// to before it follows the player anyway.
const GIVE_UP: Duration = Duration::from_millis(500);

/// The key no image is uploaded under: the document's own base paints
/// nothing, the frame having been drawn under it.
const NO_IMAGE: u64 = u64::MAX;

/// Whether the rail offers `tool` over a video: Select, Text, Hide and Crop.
/// The image-only tools are left off.
pub(super) fn on_video_rail(tool: EditorTool) -> bool {
    matches!(tool, EditorTool::Select | EditorTool::Text | EditorTool::Hide | EditorTool::Crop)
}

/// The video's `frame` under the document, drawn over the whole picture,
/// and the base the document's own paint is left: one nothing is held under.
/// A still's base comes back as it is.
pub(super) fn paint_frame<'a>(
    context: &mut RenderContext<'_>,
    (base, frame): (BaseStill<'a>, Option<(u32, u32)>),
    placement: DocumentView,
) -> Result<BaseStill<'a>, RenderError> {
    let Some(frame) = frame else {
        return Ok(base);
    };
    let rect = |size: (u32, u32)| LogicalRect { left: 0.0, top: 0.0, right: size.0 as f32, bottom: size.1 as f32 };
    context.with_document(placement, |scope| scope.draw_image_scaled(base.key, rect(frame), rect(base.size), Sampling::Cubic).map(|_| ()))?;
    Ok(BaseStill { key: NO_IMAGE, ..base })
}

/// What the chrome holds of a video: where the playhead is, whether it plays
/// and sounds, the cut points set, and the size of the frame under the
/// document.
#[derive(Clone, Debug)]
pub struct VideoView {
    playhead_ms: u64,
    playing: bool,
    muted: bool,
    /// The recording has no sound: the mute toggle is off.
    silent: bool,
    /// The cut's points, set by the person before Cut takes the stretch.
    cut_in: Option<u64>,
    cut_out: Option<u64>,
    /// The size of the frame the device holds as the base.
    frame: (u32, u32),
    /// Replace is offered: the file is still the one Hexsnap wrote.
    replace_offered: bool,
    /// What Done did for stills when the window opened, which closing keeps.
    still_done: EditorDone,
    /// The window says the recording cannot be edited, and draws no editor.
    cannot_edit: bool,
    /// What the player is yet to be asked, and the time it was last sent to:
    /// the playhead keeps there until the player's position is near it.
    asks: Vec<VideoAsk>,
    target: Option<u64>,
    /// What the pointer holds on the timeline, and where the last frame
    /// drew it.
    scrub: Option<Scrub>,
    timeline: LogicalRect,
    /// The pointer's last place across the window, where the bar's hint
    /// stands.
    pointer_x: f32,
    /// A character was typed fresh and its key has not come yet.
    fresh: bool,
    /// When `target` was sent, so a player that never comes near it is
    /// followed again after `GIVE_UP`.
    sent_at: Option<Instant>,
    /// The end of the removed span the play was last sent past, until the
    /// player shows a kept frame: a frame put out before that seek is no
    /// reason to send it there again.
    skipped: Option<u64>,
    /// Space is held down: whether a pan was begun while it was.
    space: Option<bool>,
    /// The export under way, and the link the status line keeps after one.
    export: Option<ExportShown>,
    tail: Option<ExportAct>,
}

impl VideoView {
    /// A video the editor opens on: its first frame is `frame` pixels, it is
    /// `silent` with no sound stream, and Replace is `replace_offered`.
    pub fn editing(frame: (u32, u32), silent: bool, replace_offered: bool) -> VideoView {
        VideoView {
            playhead_ms: 0,
            playing: false,
            muted: false,
            silent,
            cut_in: None,
            cut_out: None,
            frame,
            replace_offered,
            still_done: EditorDone::Replace,
            cannot_edit: false,
            asks: Vec::new(),
            target: None,
            scrub: None,
            timeline: LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
            pointer_x: 0.0,
            fresh: false,
            sent_at: None,
            skipped: None,
            space: None,
            export: None,
            tail: None,
        }
    }
}

impl EditorView {
    /// A view for a video of `still` pixels, armed as `state` remembers
    /// where the rail offers the tool; Done keeps both by default.
    pub fn restored_video(state: &EditorState, still: (u32, u32), dpi: u32, mut video: VideoView) -> EditorView {
        let mut view = EditorView::restored(state, still, dpi, true);
        if !on_video_rail(view.tool) {
            view.tool = EditorTool::Select;
        }
        video.still_done = state.done;
        view.done = EditorDone::Both;
        view.video = Some(video);
        view
    }

    /// The view of the window that says a recording cannot be edited.
    pub fn restored_cannot_edit(state: &EditorState, dpi: u32) -> EditorView {
        let mut view = EditorView::restored(state, (1, 1), dpi, false);
        let mut video = VideoView::editing((1, 1), true, false);
        (video.still_done, video.cannot_edit) = (state.done, true);
        view.video = Some(video);
        view
    }

    /// Whether the window says a recording cannot be edited.
    pub(super) fn is_cannot_edit(&self) -> bool {
        self.video.as_ref().is_some_and(|video| video.cannot_edit)
    }

    /// The tool whose parts the strip draws: with Select armed and nothing
    /// selected a still shows the pen's, dimmed, a video the text's, since
    /// text is the one mark it can make.
    pub(super) fn strip_shown(&self) -> EditorTool {
        match (self.video.is_some(), self.strip_tool()) {
            (true, EditorTool::Select) => EditorTool::Text,
            (_, tool) => tool,
        }
    }

    /// The height of the dock under the picture: 0 for a still.
    pub(super) fn dock_height(&self) -> f32 {
        if self.video.is_some() { super::layout::VIDEO_DOCK } else { 0.0 }
    }

    /// The player's state now: the playhead, whether it plays and whether it
    /// is muted, and the size of the frame it last put under the document.
    /// Whether the view changed. The playhead stays where the view sent it
    /// while the pointer holds it, or until the player's position comes near
    /// it; a player that plays leads at once.
    pub fn set_playback(&mut self, (playhead_ms, playing, muted): (u64, bool, bool), frame: Option<(u32, u32)>) -> bool {
        let Some(video) = self.video.as_mut() else {
            return false;
        };
        let was = (video.playhead_ms, video.playing, video.muted, video.frame);
        let patient = video.sent_at.is_some_and(|sent| sent.elapsed() < GIVE_UP);
        let waits = video.scrub.is_some() || (patient && video.target.is_some_and(|target| !playing && playhead_ms.abs_diff(target) > ARRIVED));
        if !waits {
            (video.playhead_ms, video.target) = (playhead_ms, None);
        }
        (video.playing, video.muted) = (playing, muted);
        video.frame = frame.unwrap_or(video.frame);
        was != (video.playhead_ms, video.playing, video.muted, video.frame)
    }

    /// The recording's time under the playhead while a video is edited: the
    /// marks that do not show then are neither drawn nor hit.
    pub(super) fn now_ms(&self) -> Option<u64> {
        self.video.as_ref().filter(|video| !video.cannot_edit).map(|video| video.playhead_ms)
    }

    /// The cut's in and out points, for a video.
    #[cfg(test)]
    pub fn cut_points(&self) -> Option<(Option<u64>, Option<u64>)> {
        self.video.as_ref().map(|video| (video.cut_in, video.cut_out))
    }

    /// Whether the recording plays and whether it is muted; none for a still.
    pub(super) fn playback(&self) -> Option<(bool, bool)> {
        self.video.as_ref().map(|video| (video.playing, video.muted))
    }

    /// Whether `mark` shows at the playhead; every mark of a still does.
    pub(super) fn shows(&self, mark: &Mark) -> bool {
        self.now_ms().is_none_or(|ms| mark.shows_at(ms))
    }

    /// The size the player should decode at to fill the picture as drawn:
    /// none for a still.
    pub fn picture_pixels(&self) -> Option<(u32, u32)> {
        self.video.as_ref().map(|_| picture::picture_size(self.still, self.zoom.zoom()))
    }

    /// The size of the frame the device holds under the document, for a video.
    pub(super) fn frame_size(&self) -> Option<(u32, u32)> {
        self.video.as_ref().map(|video| video.frame)
    }

    /// What the editor remembers of Done as it closes: a video's own choice
    /// is not the still's.
    pub(super) fn remembered_done(&self) -> EditorDone {
        self.video.as_ref().map_or(self.done, |video| video.still_done)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorView, VideoView, on_video_rail};
    use crate::config::{EditorDone, EditorState, EditorTool};

    fn editing_view() -> EditorView {
        EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true))
    }

    #[test]
    fn the_rail_offers_select_text_hide_and_crop_and_a_remembered_pen_comes_back_as_select() {
        let offered: Vec<EditorTool> = [EditorTool::Select, EditorTool::Pen, EditorTool::Text, EditorTool::Step, EditorTool::Hide, EditorTool::Crop].into_iter().filter(|tool| on_video_rail(*tool)).collect();
        assert_eq!(offered, [EditorTool::Select, EditorTool::Text, EditorTool::Hide, EditorTool::Crop]);
        let hide = EditorState { tool: EditorTool::Hide, ..EditorState::default() };
        assert_eq!(EditorView::restored_video(&hide, (1920, 1080), 96, VideoView::editing((960, 540), false, true)).tool, EditorTool::Select, "Hide is never armed on its own");
        let pen = EditorState { tool: EditorTool::Pen, ..EditorState::default() };
        assert_eq!(EditorView::restored_video(&pen, (1920, 1080), 96, VideoView::editing((960, 540), false, true)).tool, EditorTool::Select);
        let text = EditorState { tool: EditorTool::Text, ..EditorState::default() };
        assert_eq!(EditorView::restored_video(&text, (1920, 1080), 96, VideoView::editing((960, 540), false, true)).tool, EditorTool::Text);
    }

    #[test]
    fn a_video_keeps_both_by_default_and_closing_hands_back_the_stills_own_choice() {
        let remembered = EditorState { done: EditorDone::Replace, ..EditorState::default() };
        let view = EditorView::restored_video(&remembered, (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        assert_eq!(view.done, EditorDone::Both);
        assert_eq!(view.remembered().done, EditorDone::Replace, "the editor's close does not rewrite what Done did for stills");
        assert!(view.video.is_some() && view.dock_height() == 110.0);
        let still = EditorView::restored(&remembered, (800, 450), 96, true);
        assert!(still.video.is_none() && still.dock_height() == 0.0 && still.picture_pixels().is_none());
    }

    #[test]
    fn the_player_s_state_changes_the_view_only_when_something_moved() {
        let mut view = editing_view();
        assert!(!view.set_playback((0, false, false), None), "the state it opened in");
        assert!(view.set_playback((1_240, false, false), None));
        assert!(!view.set_playback((1_240, false, false), None));
        assert!(view.set_playback((1_240, true, false), None), "play started");
        assert!(view.set_playback((1_240, true, true), None), "muted");
        assert!(view.set_playback((1_240, true, true), Some((640, 360))), "a new frame size");
        assert_eq!(view.frame_size(), Some((640, 360)));
        assert!(!EditorView::restored(&EditorState::default(), (800, 450), 96, true).set_playback((5, true, false), None), "a still has no player");
    }

    #[test]
    fn the_window_that_cannot_edit_is_a_video_view_that_draws_no_editor() {
        let view = EditorView::restored_cannot_edit(&EditorState::default(), 96);
        assert!(view.is_cannot_edit() && view.video.is_some());
        assert!(!editing_view().is_cannot_edit());
    }
}
