//! What the dock's transport asks of the player, and what the view does for
//! itself meanwhile. A control or a key queues asks (`VideoAsk`) that the
//! window carries to the player after the event; the view moves its playhead
//! at once, so a held arrow steps from where the last step went, and keeps it
//! there until the player's own position arrives near it. Any edit while the
//! recording plays asks it to pause first. Cut takes the stretch between the
//! in and out points out of the document, one undo step, and the document
//! refuses to take the whole recording.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::transport_draw::TransportPart;
use super::{GIVE_UP, VideoView};
use crate::screen_tools::{Document, KeptRanges, TimeSpan, ms_of_tick, snap_ms, tick_of_ms};
use crate::ui::snap_editor::EditorView;

/// How long a new text mark shows, from the playhead.
const NEW_SPAN_MS: u64 = 3_000;
/// What Shift with an arrow moves the playhead by.
const JUMP_MS: u64 = 1_000;

/// What the view asks of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoAsk {
    Play,
    Pause,
    /// Move to `ms`: to the frame showing it when `exact`, else to the
    /// keyframe at or before it.
    Seek { ms: u64, exact: bool },
    Mute(bool),
}

/// `ms` held so a frame shows there: before the recording's end.
pub(super) fn last_frame(ms: u64, duration_ms: u64) -> u64 {
    ms.min(duration_ms.saturating_sub(1))
}

/// The time `ticks` ticks of the recorder's grid from `from_ms`, inside the
/// recording.
pub(super) fn stepped(from_ms: u64, ticks: i64, duration_ms: u64) -> u64 {
    let tick = i64::try_from(tick_of_ms(from_ms)).unwrap_or(i64::MAX).saturating_add(ticks).max(0);
    last_frame(ms_of_tick(tick.unsigned_abs()), duration_ms)
}

/// The tick `JUMP_MS` after `from_ms`, or before it, inside the recording.
pub(super) fn jumped(from_ms: u64, forward: bool, duration_ms: u64) -> u64 {
    let moved = if forward { from_ms.saturating_add(JUMP_MS) } else { from_ms.saturating_sub(JUMP_MS) };
    last_frame(snap_ms(moved), duration_ms)
}

/// Going forward, where a frame at `ms` shows once the removed spans are
/// skipped: `ms` when it is kept, else the start of the next kept range;
/// none past the last one.
pub(super) fn ahead(kept: &KeptRanges, ms: u64) -> Option<u64> {
    kept.ranges().iter().find(|range| ms < range.end_ms).map(|range| range.start_ms.max(ms))
}

/// Going back, the same: `ms` when it is kept, else the last frame kept
/// before it; none before the first range.
pub(super) fn behind(kept: &KeptRanges, ms: u64) -> Option<u64> {
    kept.ranges().iter().rev().find(|range| range.start_ms <= ms).map(|range| ms.min(range.end_ms - 1))
}

/// The kept frame nearest `ms`, the later one when two are as near.
pub(super) fn nearest(kept: &KeptRanges, ms: u64) -> u64 {
    match (behind(kept, ms), ahead(kept, ms)) {
        (Some(before), Some(after)) if ms - before < after - ms => before,
        (before, after) => after.or(before).unwrap_or(ms),
    }
}

/// The first frame kept, and the last.
pub(super) fn first_kept(kept: &KeptRanges) -> u64 {
    kept.ranges().first().map_or(0, |range| range.start_ms)
}

pub(super) fn last_kept(kept: &KeptRanges) -> u64 {
    kept.ranges().last().map_or(0, |range| range.end_ms.saturating_sub(1))
}

/// The span a text mark made with the playhead at `playhead_ms` shows in:
/// from there for `NEW_SPAN_MS`, held to the recording's end and never
/// shorter than a tick.
pub(super) fn new_span(playhead_ms: u64, duration_ms: u64) -> Option<TimeSpan> {
    let start = snap_ms(playhead_ms).min(duration_ms.saturating_sub(ms_of_tick(1)));
    TimeSpan::new(start, start.saturating_add(NEW_SPAN_MS).min(duration_ms), duration_ms)
}

impl VideoView {
    /// Queue `ask`; a seek replaces the one queued before it, the latest
    /// winning, and a pause is not asked twice running.
    fn ask(&mut self, ask: VideoAsk) {
        match ask {
            VideoAsk::Seek { .. } => self.asks.retain(|queued| !matches!(queued, VideoAsk::Seek { .. })),
            _ if self.asks.last() == Some(&ask) => return,
            _ => {}
        }
        self.asks.push(ask);
    }
}

impl EditorView {
    /// What was asked of the player since the last call.
    pub fn take_video_asks(&mut self) -> Vec<VideoAsk> {
        self.video.as_mut().map(|video| std::mem::take(&mut video.asks)).unwrap_or_default()
    }

    /// Ask the player to pause when the recording plays.
    pub(in crate::ui::snap_editor) fn pause_for_edit(&mut self) {
        if let Some(video) = self.video.as_mut().filter(|video| video.playing) {
            video.ask(VideoAsk::Pause);
        }
    }

    /// The span a mark made now shows in: from the playhead, for a video;
    /// none over a still.
    pub(in crate::ui::snap_editor) fn new_span(&self, document: &Document) -> Option<TimeSpan> {
        let (video, kept) = (self.video.as_ref()?, document.kept()?);
        new_span(video.playhead_ms, kept.duration_ms())
    }

    /// Move the playhead to `ms` and ask the player for it. Whether the
    /// playhead moved.
    pub(super) fn seek_to(&mut self, ms: u64, exact: bool) -> bool {
        let Some(video) = self.video.as_mut() else {
            return false;
        };
        if !exact && video.target == Some(ms) {
            return false;
        }
        (video.target, video.sent_at, video.skipped) = (Some(ms), Some(Instant::now()), None);
        video.ask(VideoAsk::Seek { ms, exact });
        std::mem::replace(&mut video.playhead_ms, ms) != ms
    }

    /// The recording plays and its position has come into a removed span: it
    /// goes on from the end of that span, or, with nothing kept after it,
    /// pauses on the last kept frame. A frame put out before the last skip
    /// keeps the playhead past the span instead, until `GIVE_UP`. Whether the
    /// view changed.
    pub fn follow_gaps(&mut self, document: &Document) -> bool {
        let Some(kept) = document.kept() else {
            return false;
        };
        let Some(video) = self.video.as_mut().filter(|video| !video.cannot_edit) else {
            return false;
        };
        let (ms, to) = (video.playhead_ms, ahead(kept, video.playhead_ms));
        if to == Some(ms) {
            video.skipped = None;
        }
        if !video.playing || ms >= kept.duration_ms() {
            return false;
        }
        let patient = video.sent_at.is_some_and(|sent| sent.elapsed() < GIVE_UP);
        match to {
            Some(to) if to == ms => false,
            Some(to) if patient && video.skipped == Some(to) => std::mem::replace(&mut video.playhead_ms, to) != to,
            Some(to) => {
                let moved = self.seek_to(to, true);
                if let Some(video) = self.video.as_mut() {
                    video.skipped = Some(to);
                }
                moved
            }
            None => {
                self.pause_for_edit();
                self.seek_to(last_kept(kept), true)
            }
        }
    }

    /// A transport control, or the key that stands for it, was used.
    /// Whether the view changed.
    pub(in crate::ui::snap_editor) fn transport(&mut self, part: TransportPart, document: &mut Document) -> bool {
        let Some(kept) = document.kept().map(Arc::clone) else {
            return false;
        };
        let duration = kept.duration_ms();
        let Some(video) = self.video.as_mut().filter(|video| !video.cannot_edit) else {
            return false;
        };
        let playhead = video.playhead_ms;
        match part {
            TransportPart::PlayPause if video.playing => video.ask(VideoAsk::Pause),
            // A play that starts in a removed span starts after it, and one on
            // the last kept frame or past it starts over from the first, sent
            // there even when it is the playhead so the player never starts
            // over from the recording's own start.
            TransportPart::PlayPause => {
                let over = playhead.saturating_add(ms_of_tick(1)) > last_kept(&kept);
                let from = if over { first_kept(&kept) } else { ahead(&kept, playhead).unwrap_or_else(|| first_kept(&kept)) };
                if over || from != playhead {
                    self.seek_to(from, true);
                }
                if let Some(video) = self.video.as_mut() {
                    video.target = None;
                    video.ask(VideoAsk::Play);
                }
            }
            TransportPart::Mute if video.silent => {}
            TransportPart::Mute => {
                video.muted = !video.muted;
                let muted = video.muted;
                video.ask(VideoAsk::Mute(muted));
                return true;
            }
            TransportPart::FrameBack | TransportPart::FrameForward => {
                let forward = part == TransportPart::FrameForward;
                self.pause_for_edit();
                let to = stepped(playhead, if forward { 1 } else { -1 }, duration);
                let to = if forward { ahead(&kept, to) } else { behind(&kept, to) }.unwrap_or(playhead);
                return self.seek_to(to, true);
            }
            TransportPart::MarkStart | TransportPart::MarkEnd => return self.set_point(part == TransportPart::MarkEnd, duration),
            TransportPart::Cut => return self.cut(document),
        }
        false
    }

    /// Take the stretch between the in and out points out of the recording,
    /// both points cleared once it is. A cut that would take the whole
    /// recording is refused, and the status bar says so. Whether the view
    /// changed.
    fn cut(&mut self, document: &mut Document) -> bool {
        let points = self.video.as_ref().and_then(|video| video.cut_in.zip(video.cut_out));
        let Some((from, to)) = points.filter(|(from, to)| from < to) else {
            return false;
        };
        self.pause_for_edit();
        self.note = None;
        match document.cut(from, to) {
            Ok(()) => {
                if let Some(video) = self.video.as_mut() {
                    (video.cut_in, video.cut_out) = (None, None);
                }
            }
            Err(refusal) => {
                self.refused(refusal);
            }
        }
        self.follow(document);
        true
    }

    /// Set the in point, or the out point, at the playhead. A point set past
    /// the other one clears it. Whether the view changed.
    pub(super) fn set_point(&mut self, out: bool, duration_ms: u64) -> bool {
        let Some(video) = self.video.as_mut() else {
            return false;
        };
        let at = snap_ms(video.playhead_ms).min(duration_ms);
        let was = (video.cut_in, video.cut_out);
        if out {
            video.cut_out = Some(at);
            video.cut_in = video.cut_in.filter(|from| *from < at);
        } else {
            video.cut_in = Some(at);
            video.cut_out = video.cut_out.filter(|to| *to > at);
        }
        was != (video.cut_in, video.cut_out)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{VideoAsk, ahead, behind, first_kept, jumped, last_kept, nearest, new_span, stepped};
    use crate::config::{EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{Document, EditLabel, KeptRanges, MarkKind, Pixel, StillRect, TimeSpan};
    use std::time::{Duration, Instant};
    use crate::ui::snap_editor::edit::Edit;
    use crate::ui::snap_editor::tools::{MarkNote, NewMark};
    use crate::ui::snap_editor::video::{TransportPart, VideoView};
    use crate::ui::snap_editor::EditorView;

    const INK: Pixel = Pixel { red: 255, green: 107, blue: 0 };

    fn video(duration_ms: u64) -> (EditorView, Document) {
        let view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        (view, Document::new_video(1920, 1080, duration_ms).expect("a video"))
    }

    fn text() -> MarkKind {
        MarkKind::Text { bounds: StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 }, text: "hi".to_owned(), plate: true, wrap: None }
    }

    /// The view as the player left it: at `playhead_ms`, playing or not.
    fn at(view: &mut EditorView, playhead_ms: u64, playing: bool) {
        view.set_playback((playhead_ms, playing, false), None);
    }

    fn ranges(document: &Document) -> Vec<(u64, u64)> {
        document.kept().expect("a video").ranges().iter().map(|range| (range.start_ms, range.end_ms)).collect()
    }

    #[test]
    fn a_step_is_one_tick_of_the_grid_and_a_jump_a_second_each_held_inside_the_recording() {
        assert_eq!((stepped(0, 1, 10_000), stepped(33, 1, 10_000), stepped(66, -1, 10_000)), (33, 66, 33));
        assert_eq!(stepped(0, -1, 10_000), 0, "never before the start");
        assert_eq!(stepped(9_990, 1, 10_000), 9_999, "the last frame is before the end");
        assert_eq!((jumped(5_000, true, 10_000), jumped(5_000, false, 10_000)), (6_000, 4_000));
        assert_eq!((jumped(300, false, 10_000), jumped(9_700, true, 10_000)), (0, 9_999));
        assert_eq!(jumped(5_010, true, 10_000), 6_000, "a jump lands on a tick");
    }

    #[test]
    fn a_new_text_mark_spans_the_playhead_to_three_seconds_on_clamped_to_the_end() {
        assert_eq!(new_span(2_000, 10_000), TimeSpan::new(2_000, 5_000, 10_000));
        assert_eq!(new_span(9_000, 10_000), TimeSpan::new(9_000, 10_000, 10_000), "clamped to the clip's end");
        let late = new_span(9_999, 10_000).expect("a tick of room is kept");
        assert!(late.start_ms < late.end_ms && late.end_ms == 10_000, "{late:?}");
        assert_eq!(new_span(0, 0), None, "a recording with no time");
    }

    #[test]
    fn a_mark_added_over_a_video_takes_the_playhead_s_span_and_over_a_still_none() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 4_000, false);
        view.add_mark(&mut document, NewMark { kind: text(), ink: INK, width: 16.0 });
        assert_eq!(document.marks()[0].span, TimeSpan::new(4_000, 7_000, 10_000));
        let mut still = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        let mut flat = Document::new(400, 300).expect("a document");
        still.add_mark(&mut flat, NewMark { kind: text(), ink: INK, width: 16.0 });
        assert_eq!(flat.marks()[0].span, None);
    }

    #[test]
    fn the_buttons_ask_the_player_and_a_frame_step_pauses_first() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 1_000, true);
        assert!(view.transport(TransportPart::FrameForward, &mut document));
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause, VideoAsk::Seek { ms: 1_033, exact: true }]);
        assert!(view.take_video_asks().is_empty(), "taken once");
        at(&mut view, 1_033, false);
        view.transport(TransportPart::PlayPause, &mut document);
        at(&mut view, 1_033, true);
        view.transport(TransportPart::PlayPause, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Play, VideoAsk::Pause]);
        view.transport(TransportPart::Mute, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Mute(true)]);
        view.transport(TransportPart::Mute, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Mute(false)]);
    }

    #[test]
    fn a_silent_recording_has_no_mute_to_ask_for() {
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), true, true));
        let mut document = Document::new_video(1920, 1080, 10_000).expect("a video");
        assert!(!view.transport(TransportPart::Mute, &mut document) && view.take_video_asks().is_empty());
    }

    #[test]
    fn every_edit_while_the_recording_plays_asks_it_to_pause_and_one_while_paused_asks_nothing() {
        let (mut view, mut document) = video(10_000);
        let id = document.add_with_span(text(), INK, 16.0, TimeSpan::new(1_000, 4_000, 10_000)).expect("a mark");
        at(&mut view, 500, true);
        view.make_edit(&mut document, &Edit::Span { id, span: TimeSpan { start_ms: 1_000, end_ms: 5_000 } });
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "a span dragged");
        view.add_mark(&mut document, NewMark { kind: text(), ink: INK, width: 16.0 });
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "a mark added");
        view.act(&mut document, &crate::render::RenderDevice::new().expect("a render device").text_core().measure_context(), crate::ui::snap_editor::EditorOutcome::Undo);
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "an undo");
        at(&mut view, 500, false);
        view.make_edit(&mut document, &Edit::Delete(vec![id]));
        assert!(view.take_video_asks().is_empty(), "paused already");
    }

    #[test]
    fn cut_does_nothing_until_both_points_are_set_and_then_takes_the_stretch_in_one_undo_step() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 2_000, false);
        assert!(!view.transport(TransportPart::Cut, &mut document), "no points");
        assert!(view.set_point(false, 10_000));
        assert!(!view.transport(TransportPart::Cut, &mut document), "only the in point");
        assert!(!document.can_undo());
        at(&mut view, 3_000, true);
        view.set_point(true, 10_000);
        assert!(view.transport(TransportPart::Cut, &mut document));
        assert_eq!(ranges(&document), [(0, 2_000), (3_000, 10_000)]);
        assert_eq!(document.undo_label(), Some(EditLabel::Cut));
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "playing: paused first");
        assert!(!view.transport(TransportPart::Cut, &mut document), "the points were taken with the stretch");
    }

    #[test]
    fn cutting_everything_is_refused_with_its_line_and_changes_nothing() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 0, false);
        view.set_point(false, 10_000);
        at(&mut view, 10_000, false);
        view.set_point(true, 10_000);
        assert!(view.transport(TransportPart::Cut, &mut document));
        assert_eq!(view.note, Some(MarkNote::CutAll));
        assert!(document.kept().is_some_and(|kept| kept.is_whole()) && !document.can_undo());
        at(&mut view, 5_000, false);
        view.set_point(true, 10_000);
        view.transport(TransportPart::Cut, &mut document);
        assert_eq!(view.note, None, "the next cut clears the line");
        assert_eq!(ranges(&document), [(5_000, 10_000)], "a trim at the edge");
    }

    #[test]
    fn a_point_set_past_the_other_clears_it_and_is_held_to_the_grid_and_the_recording() {
        let (mut view, _) = video(10_000);
        at(&mut view, 4_000, false);
        view.set_point(false, 10_000);
        at(&mut view, 6_000, false);
        view.set_point(true, 10_000);
        at(&mut view, 7_000, false);
        view.set_point(false, 10_000);
        assert_eq!(view.video.as_ref().map(|video| (video.cut_in, video.cut_out)), Some((Some(7_000), None)), "in past out clears it");
        at(&mut view, 3_010, false);
        view.set_point(true, 10_000);
        assert_eq!(view.video.as_ref().map(|video| (video.cut_in, video.cut_out)), Some((None, Some(3_000))), "out before in clears it, on a tick");
    }

    #[test]
    fn the_playhead_holds_where_it_was_sent_until_the_player_arrives_near_it() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 1_000, false);
        view.transport(TransportPart::FrameForward, &mut document);
        assert!(!view.set_playback((1_000, false, false), None), "a late frame from before is not followed");
        assert_eq!(view.video.as_ref().map(|video| video.playhead_ms), Some(1_033));
        view.transport(TransportPart::FrameForward, &mut document);
        assert_eq!(view.video.as_ref().map(|video| video.playhead_ms), Some(1_066), "a held arrow steps from the last step");
        assert!(view.set_playback((1_060, false, false), None), "near it: followed");
        assert_eq!(view.video.as_ref().map(|video| video.playhead_ms), Some(1_060));
        assert!(view.set_playback((9_000, false, false), None), "once arrived, the player leads again");
    }

    #[test]
    fn a_player_that_never_comes_near_the_asked_time_is_followed_again_after_half_a_second() {
        let (mut view, mut document) = video(10_000);
        at(&mut view, 1_000, false);
        view.transport(TransportPart::FrameForward, &mut document);
        assert!(!view.set_playback((1_000, false, false), None), "waiting");
        let long_ago = Instant::now().checked_sub(Duration::from_millis(600)).expect("a clock past 600 ms");
        view.video.as_mut().expect("a video view").sent_at = Some(long_ago);
        assert!(view.set_playback((1_000, false, false), None), "given up: the player leads");
        assert_eq!(view.video.as_ref().map(|video| video.playhead_ms), Some(1_000));
    }

    /// 10 s with 0 to 1 s, 4 to 5 s and 9 to 10 s removed: kept 1 to 4 s and 5 to 9 s.
    fn gapped() -> KeptRanges {
        KeptRanges::whole(10_000).and_then(|kept| kept.cut(0, 1_000).ok()).and_then(|kept| kept.cut(4_000, 5_000).ok()).and_then(|kept| kept.cut(9_000, 10_000).ok()).expect("cuts")
    }

    #[test]
    fn going_forward_a_removed_span_is_left_at_its_end_and_nothing_after_the_last_range_is_kept() {
        let kept = gapped();
        let forward = [0, 999, 1_000, 3_999, 4_000, 4_500, 4_999, 5_000, 8_999, 9_000, 9_500].map(|ms| ahead(&kept, ms));
        assert_eq!(forward, [Some(1_000), Some(1_000), Some(1_000), Some(3_999), Some(5_000), Some(5_000), Some(5_000), Some(5_000), Some(8_999), None, None]);
    }

    #[test]
    fn going_back_a_removed_span_is_left_at_the_last_frame_before_it_and_nothing_before_the_first_range_is_kept() {
        let kept = gapped();
        let back = [0, 500, 1_000, 4_000, 4_500, 5_000, 9_500, 10_000].map(|ms| behind(&kept, ms));
        assert_eq!(back, [None, None, Some(1_000), Some(3_999), Some(3_999), Some(5_000), Some(8_999), Some(8_999)]);
        assert_eq!((first_kept(&kept), last_kept(&kept)), (1_000, 8_999));
    }

    #[test]
    fn two_gaps_with_a_sliver_between_them_are_each_crossed_and_a_release_lands_on_the_nearest_kept_frame() {
        let kept = KeptRanges::whole(10_000).and_then(|kept| kept.cut(0, 1_000).ok()).and_then(|kept| kept.cut(2_000, 2_010).ok()).expect("cuts");
        assert_eq!((ahead(&kept, 2_000), behind(&kept, 2_005)), (Some(2_010), Some(1_999)));
        assert_eq!((nearest(&kept, 2_004), nearest(&kept, 2_005), nearest(&kept, 3_000)), (1_999, 2_010, 3_000));
        let kept = gapped();
        assert_eq!((nearest(&kept, 0), nearest(&kept, 4_400), nearest(&kept, 4_500), nearest(&kept, 9_500)), (1_000, 3_999, 5_000, 8_999));
    }

    /// A video of 10 s cut as `gapped` says.
    fn cut_video() -> (EditorView, Document) {
        let (view, mut document) = video(10_000);
        for (from, to) in [(0, 1_000), (4_000, 5_000), (9_000, 10_000)] {
            document.cut(from, to).expect("a cut");
        }
        (view, document)
    }

    #[test]
    fn a_play_that_reaches_a_removed_span_goes_on_after_it_or_stops_on_the_last_kept_frame() {
        let (mut view, document) = cut_video();
        at(&mut view, 3_000, true);
        assert!(!view.follow_gaps(&document) && view.take_video_asks().is_empty(), "inside a kept range");
        at(&mut view, 4_000, true);
        assert!(view.follow_gaps(&document));
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }], "the end of the span, exactly");
        at(&mut view, 9_033, true);
        view.follow_gaps(&document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause, VideoAsk::Seek { ms: 8_999, exact: true }], "nothing kept after it");
        at(&mut view, 4_500, false);
        assert!(!view.follow_gaps(&document) && view.take_video_asks().is_empty(), "paused: the person may stand anywhere");
        at(&mut view, 10_000, true);
        assert!(!view.follow_gaps(&document), "the natural end is the player's");
    }

    #[test]
    fn a_frame_from_before_the_skip_is_no_reason_to_skip_again_until_the_player_had_its_time() {
        let (mut view, document) = cut_video();
        at(&mut view, 4_000, true);
        view.follow_gaps(&document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }]);
        at(&mut view, 4_033, true);
        assert!(view.follow_gaps(&document) && view.take_video_asks().is_empty(), "the player is on its way");
        assert_eq!(view.video.as_ref().map(|video| video.playhead_ms), Some(5_000), "the playhead stays past the span");
        let long_ago = Instant::now().checked_sub(Duration::from_millis(600)).expect("a clock past 600 ms");
        view.video.as_mut().expect("a video view").sent_at = Some(long_ago);
        at(&mut view, 4_066, true);
        view.follow_gaps(&document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }], "given up: asked again");
        at(&mut view, 5_100, true);
        assert!(!view.follow_gaps(&document) && view.take_video_asks().is_empty(), "arrived");
        at(&mut view, 3_966, true);
        assert!(!view.follow_gaps(&document), "played again from before the span");
        at(&mut view, 4_000, true);
        view.follow_gaps(&document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }], "a play from before the span skips it again");
    }

    #[test]
    fn a_play_that_starts_in_a_removed_span_starts_after_it_and_the_frame_steps_never_park_in_one() {
        let (mut view, mut document) = cut_video();
        at(&mut view, 4_200, false);
        view.transport(TransportPart::PlayPause, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_000, exact: true }, VideoAsk::Play]);
        let step = |from: u64, part| {
            let (mut view, mut document) = cut_video();
            at(&mut view, from, false);
            view.transport(part, &mut document);
            view.take_video_asks()
        };
        let seek = |ms| [VideoAsk::Seek { ms, exact: true }];
        assert_eq!(step(3_966, TransportPart::FrameForward), seek(5_000), "the tick after 3 966 is in the gap");
        assert_eq!(step(5_000, TransportPart::FrameBack), seek(3_999));
        assert_eq!(step(8_966, TransportPart::FrameForward), seek(8_966), "nothing kept ahead: it stays");
    }

    #[test]
    fn play_on_the_last_kept_frame_or_past_it_starts_over_from_the_first_kept_frame() {
        let play_from = |playhead: u64| {
            let (mut view, mut document) = cut_video();
            at(&mut view, playhead, false);
            view.transport(TransportPart::PlayPause, &mut document);
            view.take_video_asks()
        };
        let over = [VideoAsk::Seek { ms: 1_000, exact: true }, VideoAsk::Play];
        assert_eq!(play_from(8_999), over, "the last kept frame, a cut tail after it");
        assert_eq!(play_from(9_500), over, "inside the cut tail");
        assert_eq!(play_from(10_000), over, "the recording's end, never through the removed head");
        assert_eq!(play_from(8_000), [VideoAsk::Play], "inside a kept range it plays on");
        let (mut view, mut document) = video(10_000);
        at(&mut view, 10_000, false);
        view.transport(TransportPart::PlayPause, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 0, exact: true }, VideoAsk::Play], "an uncut recording from its start");
        at(&mut view, 0, false);
        view.transport(TransportPart::PlayPause, &mut document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Play]);
    }

    #[test]
    fn arming_crop_or_text_or_starting_a_crop_while_the_recording_plays_pauses_it_first() {
        let (mut view, _) = video(10_000);
        at(&mut view, 1_000, true);
        assert!(!view.arm(EditorTool::Select) && view.take_video_asks().is_empty(), "Select is no edit");
        view.arm(EditorTool::Text);
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause]);
        view.arm(EditorTool::Crop);
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause]);
        view.zoom.set_canvas(LogicalRect { left: 0.0, top: 0.0, right: 1000.0, bottom: 600.0 });
        assert!(view.begin_crop(LogicalPoint { x: 500.0, y: 300.0 }), "a drag of the crop");
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause]);
        at(&mut view, 1_000, false);
        view.arm(EditorTool::Text);
        assert!(view.take_video_asks().is_empty(), "paused already");
    }

    #[test]
    fn the_selection_shows_no_frame_or_grip_while_the_recording_plays() {
        let (mut view, mut document) = video(10_000);
        let id = document.add_with_span(text(), INK, 16.0, TimeSpan::new(0, 10_000, 10_000)).expect("a mark");
        view.select_only(id);
        at(&mut view, 1_000, false);
        let paused = view.chrome(&document, &[]);
        assert!(!paused.frames.is_empty() && !paused.grips.is_empty(), "paused: the box and its grips");
        at(&mut view, 1_000, true);
        let playing = view.chrome(&document, &[]);
        assert!(playing.frames.is_empty() && playing.grips.is_empty(), "{playing:?}");
        assert_eq!(view.selection(), [id], "still selected once it pauses");
    }
}
