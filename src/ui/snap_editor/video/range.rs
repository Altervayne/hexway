//! The selected range of the timeline: the cut's in and out points seen on the
//! bar. Setting both points (the buttons, I and O) shows it, and pulling one
//! on the bar or by a handle sets both, so the two are one thing. A press that
//! comes up near where it went down is a click and scrubs; one that travels is
//! a range pulled from the place it began. The range may run either way and is
//! held to the recording and to the grid. Esc clears it, as does a press
//! outside the dock; Cut takes it out.

// -- Crate Imports --
use super::VideoView;
use super::dock_input::Scrub;
use crate::screen_tools::snap_ms;
use crate::ui::snap_editor::EditorView;

/// How far the pointer travels along the bar, in DIPs, before a press is a
/// drag and no longer a click.
pub(super) const DRAG_SLACK: f32 = 4.0;

/// The range the timeline shows, and whether it is being pulled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Band {
    pub from: u64,
    pub to: u64,
    pub pulled: bool,
}

/// The time a range end pulled to `pointer_ms` takes: the grid's nearest tick,
/// inside the recording.
pub(super) fn pulled_to(pointer_ms: u64, duration_ms: u64) -> u64 {
    snap_ms(pointer_ms).min(duration_ms)
}

/// The two ends in time order, whichever way the range was pulled.
pub(super) fn ordered(one: u64, other: u64) -> (u64, u64) {
    (one.min(other), one.max(other))
}

impl VideoView {
    /// The part the points select: both set, the in before the out.
    pub(super) fn selected(&self) -> Option<(u64, u64)> {
        self.cut_in.zip(self.cut_out).filter(|(from, to)| from < to)
    }

    /// Whether a range is held by the pointer, which the points wait for.
    pub(super) fn pulling(&self) -> bool {
        matches!(self.scrub, Some(Scrub::Range { .. }))
    }

    /// The range the timeline shows: the one pulled, else the one selected.
    pub(super) fn band(&self) -> Option<Band> {
        match self.scrub {
            Some(Scrub::Range { fixed, to }) => Some(ordered(fixed, to)).filter(|(from, to)| from < to).map(|(from, to)| Band { from, to, pulled: true }),
            _ => self.selected().map(|(from, to)| Band { from, to, pulled: false }),
        }
    }

    /// How long the selected range is: the time Cut takes out.
    pub(super) fn selected_len(&self) -> Option<u64> {
        self.selected().map(|(from, to)| to - from)
    }
}

impl EditorView {
    /// Esc over a recording: a range being pulled is let go and the points
    /// stay as they were; with none held, the points clear. Whether anything
    /// changed.
    pub(in crate::ui::snap_editor) fn escape_range(&mut self) -> bool {
        let Some(video) = self.video.as_mut() else {
            return false;
        };
        if matches!(video.scrub, Some(Scrub::Range { .. } | Scrub::Bar { .. })) {
            video.scrub = None;
            return true;
        }
        let points = (video.cut_in, video.cut_out);
        (video.cut_in, video.cut_out) = (None, None);
        points != (None, None)
    }

    /// A press outside the dock: a selected range is cleared; a lone point,
    /// which is no range yet, stays. Whether the view changed.
    pub(super) fn clear_range(&mut self) -> bool {
        let Some(video) = self.video.as_mut().filter(|video| video.selected().is_some()) else {
            return false;
        };
        (video.cut_in, video.cut_out) = (None, None);
        true
    }

    /// The pointer's last place across the window while the bar has no range
    /// to show: where the hint over the bar belongs. None when no hint is due.
    pub(in crate::ui::snap_editor) fn hint_at(&self) -> Option<f32> {
        self.video.as_ref().filter(|video| !video.cannot_edit && video.selected().is_none() && video.scrub.is_none()).map(|video| video.pointer_x)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Band, ordered, pulled_to};
    use crate::config::EditorState;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{Document, EditLabel};
    use crate::ui::snap_editor::EditorView;
    use crate::ui::snap_editor::target::EditorTarget;
    use crate::ui::snap_editor::video::{ChipEnd, TransportPart, VideoAsk, VideoView};

    /// A video of 10 s whose timeline was drawn 1000 DIPs wide from x 100,
    /// so a DIP is 10 ms.
    fn drawn() -> (EditorView, Document) {
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        let document = Document::new_video(1920, 1080, 10_000).expect("a video");
        view.video.as_mut().expect("a video view").timeline = LogicalRect { left: 100.0, top: 440.0, right: 1100.0, bottom: 510.0 };
        (view, document)
    }

    fn x(ms: u64) -> LogicalPoint {
        LogicalPoint { x: 100.0 + ms as f32 / 10.0, y: 465.0 }
    }

    fn points(view: &EditorView) -> (Option<u64>, Option<u64>) {
        view.cut_points().expect("a video view")
    }

    /// Pull a range from `from_ms` to `to_ms` on the bar and let go there.
    fn pull(view: &mut EditorView, document: &mut Document, (from_ms, to_ms): (u64, u64)) {
        view.dock_press(document, x(from_ms), Some(EditorTarget::Bar));
        view.dock_drag(document, x(to_ms));
        view.dock_release(document, x(to_ms));
    }

    #[test]
    fn the_ends_are_snapped_to_the_grid_held_to_the_recording_and_ordered_either_way() {
        assert_eq!((pulled_to(5_015, 10_000), pulled_to(5_020, 10_000)), (5_000, 5_033), "the nearest tick");
        assert_eq!(pulled_to(10_000, 9_990), 9_990, "never past the end");
        assert_eq!((ordered(3_000, 5_000), ordered(5_000, 3_000)), ((3_000, 5_000), (3_000, 5_000)));
    }

    #[test]
    fn a_drag_on_the_bar_selects_a_range_in_either_direction_and_sets_the_points() {
        let (mut view, mut document) = drawn();
        pull(&mut view, &mut document, (3_000, 5_015));
        assert_eq!(points(&view), (Some(3_000), Some(5_000)), "the far end snapped to its tick");
        pull(&mut view, &mut document, (6_000, 2_000));
        assert_eq!(points(&view), (Some(2_000), Some(6_000)), "right to left: the earlier end is the in point");
        pull(&mut view, &mut document, (8_000, 99_999));
        assert_eq!(points(&view), (Some(8_000), Some(10_000)), "past the bar's end is its end");
        pull(&mut view, &mut document, (1_000, 0));
        view.dock_press(&document, LogicalPoint { x: 500.0, y: 465.0 }, Some(EditorTarget::Bar));
        view.dock_drag(&document, LogicalPoint { x: 5.0, y: 465.0 });
        assert_eq!(view.video.as_ref().and_then(VideoView::band), Some(Band { from: 0, to: 4_000, pulled: true }), "past the start is 0");
        assert!(view.take_video_asks().is_empty(), "a drag asks nothing of the player");
    }

    #[test]
    fn a_range_being_pulled_shows_at_once_and_the_points_wait_for_the_release() {
        let (mut view, mut document) = drawn();
        view.dock_press(&document, x(3_000), Some(EditorTarget::Bar));
        assert!(view.video.as_ref().and_then(VideoView::band).is_none(), "a press alone shows nothing");
        assert!(view.dock_drag(&document, x(3_200)), "the slack is passed");
        assert_eq!(view.video.as_ref().and_then(VideoView::band), Some(Band { from: 3_000, to: 3_200, pulled: true }));
        assert_eq!(points(&view), (None, None));
        assert!(!view.dock_drag(&document, x(3_200)), "the same place changes nothing");
        view.dock_release(&mut document, x(3_200));
        assert_eq!(view.video.as_ref().and_then(VideoView::band), Some(Band { from: 3_000, to: 3_200, pulled: false }));
        assert_eq!(points(&view), (Some(3_000), Some(3_200)));
    }

    #[test]
    fn a_click_on_the_bar_scrubs_and_a_press_that_travels_selects_and_never_scrubs() {
        let (mut view, mut document) = drawn();
        view.dock_press(&document, x(3_000), Some(EditorTarget::Bar));
        assert!(view.take_video_asks().is_empty(), "the press waits to know what it is");
        view.dock_drag(&document, x(3_030));
        view.dock_release(&mut document, x(3_030));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 3_033, exact: true }], "3 DIPs is still a click: the playhead goes there");
        assert_eq!(points(&view), (None, None));
        pull(&mut view, &mut document, (3_000, 4_000));
        assert!(view.take_video_asks().iter().all(|ask| !matches!(ask, VideoAsk::Seek { .. })), "a drag does not move the playhead");
        view.dock_press(&document, x(3_000), Some(EditorTarget::Timeline));
        view.dock_drag(&document, x(4_000));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 4_000, exact: false }], "a drag on the ruler scrubs");
    }

    #[test]
    fn a_press_on_the_bar_while_playing_pauses_first() {
        let (mut view, document) = drawn();
        view.set_playback((1_000, true, false), None);
        view.dock_press(&document, x(3_000), Some(EditorTarget::Bar));
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause]);
    }

    #[test]
    fn the_buttons_and_the_keys_set_the_band_and_the_handles_pull_its_ends_across_each_other() {
        let (mut view, mut document) = drawn();
        view.set_playback((2_000, false, false), None);
        view.transport(TransportPart::MarkStart, &mut document);
        assert!(view.video.as_ref().and_then(VideoView::band).is_none(), "one point is no band");
        view.set_playback((4_000, false, false), None);
        view.transport(TransportPart::MarkEnd, &mut document);
        assert_eq!(view.video.as_ref().and_then(VideoView::band), Some(Band { from: 2_000, to: 4_000, pulled: false }));
        view.dock_press(&document, x(4_000), Some(EditorTarget::RangeEnd(ChipEnd::End)));
        view.dock_drag(&document, x(7_000));
        assert_eq!(view.video.as_ref().and_then(VideoView::band), Some(Band { from: 2_000, to: 7_000, pulled: true }));
        view.dock_release(&mut document, x(7_000));
        assert_eq!(points(&view), (Some(2_000), Some(7_000)), "the out point followed the handle");
        view.dock_press(&document, x(2_000), Some(EditorTarget::RangeEnd(ChipEnd::Start)));
        view.dock_drag(&document, x(9_000));
        view.dock_release(&mut document, x(9_000));
        assert_eq!(points(&view), (Some(7_000), Some(9_000)), "dragged past the other end: the ends swap");
        view.dock_press(&document, x(7_000), Some(EditorTarget::RangeEnd(ChipEnd::Start)));
        view.dock_drag(&document, x(7_000));
        view.dock_release(&mut document, x(7_000));
        assert_eq!(points(&view), (Some(7_000), Some(9_000)), "a handle let go where it was changes nothing");
    }

    #[test]
    fn cut_takes_the_pulled_range_in_one_undo_step() {
        let (mut view, mut document) = drawn();
        pull(&mut view, &mut document, (3_000, 5_000));
        assert!(view.transport(TransportPart::Cut, &mut document));
        let kept: Vec<_> = document.kept().expect("a video").ranges().iter().map(|range| (range.start_ms, range.end_ms)).collect();
        assert_eq!(kept, [(0, 3_000), (5_000, 10_000)]);
        assert_eq!(document.undo_label(), Some(EditLabel::Cut));
        assert_eq!(points(&view), (None, None), "the band becomes the gap");
    }

    #[test]
    fn esc_clears_the_range_or_the_one_in_the_making_and_a_press_outside_the_dock_clears_a_whole_one_only() {
        let (mut view, mut document) = drawn();
        pull(&mut view, &mut document, (3_000, 5_000));
        assert!(view.escape(), "Esc clears the range");
        assert_eq!(points(&view), (None, None));
        assert!(!view.escape(), "and has nothing left to do");
        view.dock_press(&document, x(3_000), Some(EditorTarget::Bar));
        view.dock_drag(&document, x(5_000));
        assert!(view.escape(), "Esc mid-drag lets it go");
        assert!(!view.dock_drag(&document, x(6_000)) && points(&view) == (None, None));
        pull(&mut view, &mut document, (3_000, 5_000));
        view.dock_press(&document, x(3_000), Some(EditorTarget::Transport(TransportPart::PlayPause)));
        assert_eq!(points(&view), (Some(3_000), Some(5_000)), "a press in the dock keeps it");
        assert!(view.dock_press(&document, x(0), None), "a press on the picture clears it");
        assert_eq!(points(&view), (None, None));
        view.set_playback((2_000, false, false), None);
        view.transport(TransportPart::MarkStart, &mut document);
        view.dock_press(&document, x(0), None);
        assert_eq!(points(&view), (Some(2_000), None), "a lone point is no range: a press elsewhere leaves it");
        assert!(view.escape() && points(&view) == (None, None), "Esc clears even that");
    }

    #[test]
    fn the_hint_belongs_over_a_bar_with_no_range_and_goes_while_one_is_selected_or_held() {
        let (mut view, mut document) = drawn();
        view.dock_drag(&document, x(2_500));
        assert_eq!(view.hint_at(), Some(350.0), "the pointer's place");
        pull(&mut view, &mut document, (3_000, 5_000));
        assert_eq!(view.hint_at(), None, "a range is selected");
        view.escape();
        view.dock_press(&document, x(1_000), Some(EditorTarget::Bar));
        assert_eq!(view.hint_at(), None, "a press is held");
    }
}
