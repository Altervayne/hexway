//! The pointer on the dock's timeline. A press on the ruler or the empty lane
//! puts the playhead under the pointer and holds it there as the pointer
//! moves: while it is held the player is sent the keyframe at or before each
//! place, and on release the exact frame. A press on the bar does the same on
//! release when it comes up where it went down (a click), and when it travels
//! pulls a range from there, as does a press on a handle of the range selected
//! (`range`). A press elsewhere than the dock clears a range selected. A press on a text chip selects
//! its mark and parks the playhead inside its span, and a press on the end
//! handle of the selected chip pulls that end: the span shows its new ends as
//! the pointer moves and the mark takes them as one undo step on release. A
//! pointer that goes beyond the bar is held to its ends, the playhead may cross
//! a removed span while it is held and lands on the nearest kept frame, and a span end is held
//! to the grid, never closer to its other end than a tick.

// -- Crate Imports --
use super::VideoView;
use super::range::{DRAG_SLACK, ordered, pulled_to};
use super::timeline::Timeline;
use super::transport::{last_frame, nearest};
use crate::render::LogicalPoint;
use crate::screen_tools::{Document, MarkId, TimeSpan, ms_of_tick, snap_ms};
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::edit::Edit;
use crate::ui::snap_editor::target::EditorTarget;

/// A chip's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipEnd {
    Start,
    End,
}

/// What the pointer holds on the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Scrub {
    /// The playhead follows the pointer.
    Playhead,
    /// A chip's end follows it: the span the mark had and the one it shows.
    Chip { id: MarkId, end: ChipEnd, was: TimeSpan, now: TimeSpan },
    /// A press on the bar at `x` that has not travelled yet: a click scrubs,
    /// a drag pulls a range.
    Bar { x: f32 },
    /// A range is pulled: the end that stays and the end the pointer holds.
    Range { fixed: u64, to: u64 },
}

/// `was` with its `end` moved to the grid time nearest `to_ms`, kept inside
/// the recording and a tick away from its other end. A time less than a tick
/// short of the recording's end is its end, so the whole recording is reachable
/// when its length is off the grid.
pub(super) fn dragged_span(was: TimeSpan, end: ChipEnd, to_ms: u64, duration_ms: u64) -> TimeSpan {
    let (mut to, least) = (snap_ms(to_ms), ms_of_tick(1));
    if to + least > duration_ms {
        to = duration_ms;
    }
    match end {
        ChipEnd::Start => TimeSpan { start_ms: to.min(was.end_ms.saturating_sub(least)), ..was },
        ChipEnd::End => TimeSpan { end_ms: to.max(was.start_ms + least).min(duration_ms), ..was },
    }
}

impl VideoView {
    /// The span pulled to its new ends, with the mark it is, while a chip's
    /// end is held.
    pub(super) fn chip_preview(&self) -> Option<(MarkId, TimeSpan)> {
        match self.scrub {
            Some(Scrub::Chip { id, now, .. }) => Some((id, now)),
            _ => None,
        }
    }
}

impl EditorView {
    /// The timeline as the last frame drew it, over `document`.
    fn dock_timeline(&self, document: &Document) -> Option<Timeline> {
        let video = self.video.as_ref().filter(|video| !video.cannot_edit)?;
        Some(Timeline::new(video.timeline, document.kept()?.duration_ms()))
    }

    fn scrub(&self) -> Option<Scrub> {
        self.video.as_ref().and_then(|video| video.scrub)
    }

    /// The pointer went down at `at` over `over`: the playhead, a range or a
    /// chip's end is taken, or a chip selected; a press beyond the dock
    /// clears a range selected. Whether the view changed.
    pub fn dock_press(&mut self, document: &Document, at: LogicalPoint, over: Option<EditorTarget>) -> bool {
        let in_dock = matches!(
            over,
            Some(EditorTarget::Timeline | EditorTarget::Bar | EditorTarget::Chip(_) | EditorTarget::ChipEnd(..) | EditorTarget::RangeEnd(_) | EditorTarget::Transport(_))
        );
        let cleared = !in_dock && self.dock_timeline(document).is_some() && self.clear_range();
        self.press_target(document, at, over) | cleared
    }

    fn press_target(&mut self, document: &Document, at: LogicalPoint, over: Option<EditorTarget>) -> bool {
        let Some(timeline) = self.dock_timeline(document) else {
            return false;
        };
        let span_of = |id: MarkId| document.mark(id).and_then(|mark| mark.span);
        match over {
            Some(EditorTarget::Timeline) => {
                self.pause_for_edit();
                self.set_scrub(Some(Scrub::Playhead));
                self.seek_to(timeline.ms_at(at.x), false);
                true
            }
            Some(EditorTarget::Bar) => {
                self.pause_for_edit();
                self.set_scrub(Some(Scrub::Bar { x: at.x }));
                true
            }
            Some(EditorTarget::RangeEnd(end)) => {
                let Some((from, to)) = self.video.as_ref().and_then(VideoView::selected) else {
                    return false;
                };
                self.pause_for_edit();
                let (fixed, held) = if end == ChipEnd::Start { (to, from) } else { (from, to) };
                self.set_scrub(Some(Scrub::Range { fixed, to: held }));
                true
            }
            Some(EditorTarget::Chip(id)) => {
                let Some(span) = span_of(id) else {
                    return false;
                };
                self.select_only(id);
                self.follow(document);
                let inside = self.video.as_ref().is_some_and(|video| span.start_ms <= video.playhead_ms && video.playhead_ms < span.end_ms);
                if !inside {
                    self.seek_to(span.start_ms, true);
                }
                true
            }
            Some(EditorTarget::ChipEnd(id, end)) => span_of(id).is_some_and(|span| {
                self.set_scrub(Some(Scrub::Chip { id, end, was: span, now: span }));
                true
            }),
            _ => false,
        }
    }

    fn set_scrub(&mut self, scrub: Option<Scrub>) {
        if let Some(video) = self.video.as_mut() {
            video.scrub = scrub;
        }
    }

    /// The pointer moved to `at`: what it holds follows. Whether the view
    /// changed.
    pub fn dock_drag(&mut self, document: &Document, at: LogicalPoint) -> bool {
        if let Some(video) = self.video.as_mut() {
            video.pointer_x = at.x;
        }
        let (Some(scrub), Some(timeline)) = (self.scrub(), self.dock_timeline(document)) else {
            return false;
        };
        let to = timeline.ms_at(at.x);
        let pulled = pulled_to(to, timeline.duration_ms);
        match scrub {
            Scrub::Playhead => self.seek_to(to, false),
            Scrub::Bar { x } if (at.x - x).abs() < DRAG_SLACK => false,
            Scrub::Bar { x } => {
                self.set_scrub(Some(Scrub::Range { fixed: pulled_to(timeline.ms_at(x), timeline.duration_ms), to: pulled }));
                true
            }
            Scrub::Range { fixed, to: was } => {
                self.set_scrub(Some(Scrub::Range { fixed, to: pulled }));
                pulled != was
            }
            Scrub::Chip { id, end, was, now } => {
                let next = dragged_span(was, end, to, timeline.duration_ms);
                self.set_scrub(Some(Scrub::Chip { id, end, was, now: next }));
                next != now
            }
        }
    }

    /// The pointer came up at `at`: the playhead goes to the exact frame
    /// there (a click on the bar too), a pulled range becomes the cut's
    /// points, or the chip's mark takes its new span in one undo step.
    /// Whether the view changed.
    pub fn dock_release(&mut self, document: &mut Document, at: LogicalPoint) -> bool {
        let (Some(scrub), Some(timeline)) = (self.scrub(), self.dock_timeline(document)) else {
            return false;
        };
        self.set_scrub(None);
        match scrub {
            Scrub::Playhead | Scrub::Bar { .. } => {
                let snapped = snap_ms(timeline.ms_at(at.x));
                let to = last_frame(document.kept().map_or(snapped, |kept| nearest(kept, snapped)), timeline.duration_ms);
                self.seek_to(to, true);
            }
            Scrub::Range { fixed, to } => {
                let (from, end) = ordered(fixed, to);
                if let Some(video) = self.video.as_mut().filter(|_| from < end) {
                    (video.cut_in, video.cut_out) = (Some(from), Some(end));
                }
            }
            Scrub::Chip { id, was, now, .. } => {
                if now != was {
                    self.make_edit(document, &Edit::Span { id, span: now });
                }
            }
        }
        true
    }

    /// What the pointer held is let go without a release (the capture was
    /// lost): the playhead asks for the exact frame it stands on, a chip's end
    /// goes back. Whether the view changed.
    pub(in crate::ui::snap_editor) fn drop_scrub(&mut self) -> bool {
        let Some(scrub) = self.scrub() else {
            return false;
        };
        self.set_scrub(None);
        if scrub == Scrub::Playhead {
            let ms = self.video.as_ref().map_or(0, |video| video.playhead_ms);
            self.seek_to(ms, true);
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChipEnd, dragged_span};
    use crate::config::EditorState;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{Document, EditLabel, MarkKind, MarkTag, Pixel, StillRect, TimeSpan};
    use crate::ui::snap_editor::target::EditorTarget;
    use crate::ui::snap_editor::video::transport::VideoAsk;
    use crate::ui::snap_editor::video::VideoView;
    use crate::ui::snap_editor::EditorView;

    const INK: Pixel = Pixel { red: 255, green: 107, blue: 0 };

    fn span(start_ms: u64, end_ms: u64) -> TimeSpan {
        TimeSpan { start_ms, end_ms }
    }

    fn text() -> MarkKind {
        MarkKind::Text { bounds: StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 }, text: "hi".to_owned(), plate: true, wrap: None }
    }

    /// A video of 10 s whose timeline was drawn 1000 DIPs wide from x 100,
    /// so a DIP is 10 ms, with one text mark over 2 to 5 s.
    fn drawn() -> (EditorView, Document, crate::screen_tools::MarkId) {
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        let mut document = Document::new_video(1920, 1080, 10_000).expect("a video");
        let id = document.add_with_span(text(), INK, 16.0, TimeSpan::new(2_000, 5_000, 10_000)).expect("a mark");
        let area = LogicalRect { left: 100.0, top: 440.0, right: 1100.0, bottom: 510.0 };
        view.video.as_mut().expect("a video view").timeline = area;
        (view, document, id)
    }

    fn x(ms: u64) -> LogicalPoint {
        LogicalPoint { x: 100.0 + ms as f32 / 10.0, y: 450.0 }
    }

    #[test]
    fn a_span_end_follows_the_pointer_on_the_grid_and_keeps_a_tick_between_its_ends_inside_the_recording() {
        let was = span(2_000, 5_000);
        assert_eq!(dragged_span(was, ChipEnd::End, 7_010, 10_000), span(2_000, 7_000), "the grid's nearest tick");
        assert_eq!(dragged_span(was, ChipEnd::Start, 500, 10_000), span(500, 5_000), "the start moves earlier too");
        assert_eq!(dragged_span(was, ChipEnd::End, 99_999, 10_000), span(2_000, 10_000), "held to the recording's end");
        assert_eq!(dragged_span(was, ChipEnd::Start, 0, 10_000), span(0, 5_000), "held to its start");
        assert_eq!(dragged_span(was, ChipEnd::End, 1_000, 10_000), span(2_000, 2_033), "not past the start: a tick of span stays");
        assert_eq!(dragged_span(was, ChipEnd::Start, 9_000, 10_000), span(4_967, 5_000), "not past the end");
    }

    #[test]
    fn a_span_end_dragged_to_either_end_of_the_recording_lands_on_it_even_when_its_length_is_off_the_grid() {
        let was = span(2_000, 5_000);
        assert_eq!(dragged_span(was, ChipEnd::End, 10_010, 10_010), span(2_000, 10_010), "the end itself, not the grid tick before it");
        assert_eq!(dragged_span(was, ChipEnd::End, 10_000, 10_010), span(2_000, 10_010), "less than a tick short is the end");
        assert_eq!(dragged_span(was, ChipEnd::End, 9_970, 10_010), span(2_000, 9_966), "a tick or more short stays on the grid");
        assert_eq!(dragged_span(was, ChipEnd::Start, 0, 10_010), span(0, 5_000));
        assert_eq!(dragged_span(span(9_000, 10_010), ChipEnd::Start, 10_010, 10_010), span(9_000 + 977, 10_010), "a tick of span stays");
    }

    /// A video of 10 s with a solid hide over 1 to 4 s and a mosaic over 6 to 8 s.
    fn hidden() -> (EditorView, Document, crate::screen_tools::MarkId, crate::screen_tools::MarkId) {
        let (view, mut document, _) = drawn();
        let bounds = StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 };
        let solid = document.add_with_span(MarkKind::Solid { bounds }, INK, 1.0, TimeSpan::new(1_000, 4_000, 10_000)).expect("a hide");
        let mosaic = document.add_with_span(MarkKind::Mosaic { bounds, block: 20 }, INK, 1.0, TimeSpan::new(6_000, 8_000, 10_000)).expect("a hide");
        (view, document, solid, mosaic)
    }

    #[test]
    fn a_click_on_a_hide_chip_selects_its_mark_and_parks_the_playhead_inside_its_span_only_when_outside() {
        let (mut view, document, solid, mosaic) = hidden();
        view.set_playback((8_500, false, false), None);
        assert!(view.dock_press(&document, x(2_000), Some(EditorTarget::Chip(solid))));
        assert_eq!(view.selection(), [solid], "the picture's selection follows the chip");
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 1_000, exact: true }], "the span's start");
        view.set_playback((1_000, false, false), None);
        view.set_playback((7_000, false, false), None);
        view.dock_press(&document, x(7_000), Some(EditorTarget::Chip(mosaic)));
        assert_eq!(view.selection(), [mosaic]);
        assert!(view.take_video_asks().is_empty(), "already inside: it stays");
    }

    #[test]
    fn a_hide_chip_end_pulled_to_either_end_of_the_video_is_one_undo_step_and_the_whole_video_is_reachable() {
        let (mut view, mut document, solid, _) = hidden();
        view.select_only(solid);
        assert!(view.dock_press(&document, x(4_000), Some(EditorTarget::ChipEnd(solid, ChipEnd::End))));
        assert!(view.dock_drag(&document, x(9_000)));
        view.dock_drag(&document, LogicalPoint { x: 5_000.0, y: 500.0 });
        assert_eq!(view.video.as_ref().and_then(|video| video.chip_preview()), Some((solid, span(1_000, 10_000))), "held to the end while pulled");
        assert!(view.dock_release(&mut document, LogicalPoint { x: 5_000.0, y: 500.0 }));
        assert_eq!(document.mark(solid).and_then(|mark| mark.span), TimeSpan::new(1_000, 10_000, 10_000));
        assert_eq!(document.undo_label(), Some(EditLabel::Resized));
        view.dock_press(&document, x(1_000), Some(EditorTarget::ChipEnd(solid, ChipEnd::Start)));
        view.dock_drag(&document, LogicalPoint { x: 40.0, y: 500.0 });
        view.dock_release(&mut document, LogicalPoint { x: 40.0, y: 500.0 });
        assert_eq!(document.mark(solid).and_then(|mark| mark.span), TimeSpan::new(0, 10_000, 10_000), "the whole video, never forced");
        assert!(document.undo() && document.undo());
        assert_eq!(document.mark(solid).and_then(|mark| mark.span), TimeSpan::new(1_000, 4_000, 10_000), "two pulls, two steps");
    }

    #[test]
    fn a_press_on_the_timeline_holds_the_playhead_on_keyframes_and_the_release_asks_for_the_exact_frame() {
        let (mut view, mut document, _) = drawn();
        assert!(view.dock_press(&document, x(3_000), Some(EditorTarget::Timeline)));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 3_000, exact: false }]);
        assert!(view.dock_drag(&document, x(4_015)));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 4_015, exact: false }], "a keyframe while dragging, at the pointer");
        assert!(!view.dock_drag(&document, x(4_015)), "the same place asks nothing");
        assert!(view.take_video_asks().is_empty());
        assert!(view.dock_release(&mut document, x(4_015)));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 4_000, exact: true }], "the exact frame, on the grid");
        assert!(!view.dock_drag(&document, x(6_000)), "nothing is held any more");
    }

    #[test]
    fn a_drag_beyond_the_bar_is_held_to_its_ends_and_the_last_frame_is_before_the_end() {
        let (mut view, mut document, _) = drawn();
        view.dock_press(&document, x(100), Some(EditorTarget::Timeline));
        view.take_video_asks();
        view.dock_drag(&document, LogicalPoint { x: 40.0, y: 450.0 });
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 0, exact: false }]);
        view.dock_drag(&document, LogicalPoint { x: 5_000.0, y: 450.0 });
        view.dock_release(&mut document, LogicalPoint { x: 5_000.0, y: 450.0 });
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 9_999, exact: true }]);
    }

    #[test]
    fn a_scrub_may_cross_a_removed_span_and_the_release_lands_on_the_nearest_kept_frame() {
        let (mut view, mut document, _) = drawn();
        document.cut(4_000, 5_000).expect("a cut");
        view.dock_press(&document, x(3_000), Some(EditorTarget::Timeline));
        view.dock_drag(&document, x(4_400));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 4_400, exact: false }], "held on the gap while the pointer is");
        view.dock_release(&mut document, x(4_400));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 3_999, exact: true }]);
        view.dock_press(&document, x(4_600), Some(EditorTarget::Timeline));
        view.dock_release(&mut document, x(4_600));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }]);
    }

    #[test]
    fn a_press_while_playing_pauses_it() {
        let (mut view, document, _) = drawn();
        view.set_playback((1_000, true, false), None);
        view.dock_press(&document, x(3_000), Some(EditorTarget::Timeline));
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause, VideoAsk::Seek { ms: 3_000, exact: false }]);
    }

    #[test]
    fn a_click_on_a_chip_selects_its_mark_and_parks_the_playhead_inside_its_span_only_when_outside() {
        let (mut view, document, id) = drawn();
        view.set_playback((8_000, false, false), None);
        assert!(view.dock_press(&document, x(3_000), Some(EditorTarget::Chip(id))));
        assert_eq!(view.selection(), [id]);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 2_000, exact: true }], "the span's start");
        view.set_playback((2_000, false, false), None);
        view.set_playback((3_500, false, false), None);
        view.dock_press(&document, x(3_000), Some(EditorTarget::Chip(id)));
        assert!(view.take_video_asks().is_empty(), "already inside: it stays");
    }

    #[test]
    fn a_chip_end_pulled_is_one_undo_step_on_release_and_nothing_before_it() {
        let (mut view, mut document, id) = drawn();
        view.select_only(id);
        assert!(view.dock_press(&document, x(5_000), Some(EditorTarget::ChipEnd(id, ChipEnd::End))));
        assert!(view.dock_drag(&document, x(6_000)));
        assert_eq!(document.mark(id).and_then(|mark| mark.span), TimeSpan::new(2_000, 5_000, 10_000), "the document waits for the release");
        assert_eq!(view.video.as_ref().and_then(|video| video.chip_preview()), Some((id, span(2_000, 6_000))));
        view.dock_drag(&document, x(6_500));
        assert!(view.dock_release(&mut document, x(6_500)));
        assert_eq!(document.mark(id).and_then(|mark| mark.span), TimeSpan::new(2_000, 6_500, 10_000));
        assert_eq!(document.undo_label(), Some(EditLabel::Resized));
        assert!(document.undo(), "one step took the end back");
        assert_eq!(document.mark(id).and_then(|mark| mark.span), TimeSpan::new(2_000, 5_000, 10_000));
        assert!(view.take_video_asks().is_empty(), "the playhead did not move");
    }

    #[test]
    fn a_chip_end_released_where_it_was_makes_no_step_and_losing_the_pointer_lets_go() {
        let (mut view, mut document, id) = drawn();
        view.dock_press(&document, x(2_000), Some(EditorTarget::ChipEnd(id, ChipEnd::Start)));
        view.dock_release(&mut document, x(2_000));
        assert_eq!(document.undo_label(), Some(EditLabel::Added(MarkTag::Text)), "no step was made");
        view.dock_press(&document, x(3_000), Some(EditorTarget::Timeline));
        view.take_video_asks();
        assert!(view.let_go());
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 3_000, exact: true }], "the frame it stands on");
        assert!(!view.dock_drag(&document, x(7_000)));
    }
}
