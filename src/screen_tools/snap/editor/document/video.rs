//! A document over a video: the same marks and undo as a still's, with the
//! parts of the recording kept beside the crop. A cut is one undo step, as a
//! crop is, and a text span stays in source time through every cut. The
//! document knows the video's size and length; the frames live elsewhere.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::{Document, EditLabel};
use crate::screen_tools::snap::editor::kept_ranges::KeptRanges;
use crate::screen_tools::snap::editor::limits::Refusal;
use crate::screen_tools::snap::editor::mark::TimeSpan;

impl Document {
    /// An empty document over a video of `width` by `height` pixels lasting
    /// `duration_ms`, kept whole and clean. Refused when the picture has no
    /// pixel or is past the size an editor opens, or the video has no time.
    pub fn new_video(width: u32, height: u32, duration_ms: u64) -> Result<Document, Refusal> {
        let kept = KeptRanges::whole(duration_ms).ok_or(Refusal::Span)?;
        let mut document = Document::new(width, height)?;
        document.states[0].kept = Some(Arc::new(kept));
        Ok(document)
    }

    /// Whether the document is over a video.
    pub fn is_video(&self) -> bool {
        self.state().kept.is_some()
    }

    /// The parts of the recording kept; none over a still.
    pub fn kept(&self) -> Option<&Arc<KeptRanges>> {
        self.state().kept.as_ref()
    }

    /// Takes the stretch from `in_ms` up to `out_ms` of the source out of the
    /// output (a trim is a cut at an edge). Refused with `Refusal::EmptyCut`
    /// when nothing would be left. A stretch that changes nothing, or any cut
    /// over a still, adds no undo step.
    pub fn cut(&mut self, in_ms: u64, out_ms: u64) -> Result<(), Refusal> {
        let Some(kept) = self.kept() else {
            return Ok(());
        };
        let next = kept.cut(in_ms, out_ms)?;
        if next == **kept {
            return Ok(());
        }
        self.push(self.marks().to_vec(), self.crop(), EditLabel::Cut);
        self.states[self.at].kept = Some(Arc::new(next));
        Ok(())
    }

    /// Whether a mark may show during `span`: any span over a still, else
    /// one that starts before it ends, inside the recording.
    pub(super) fn span_fits(&self, span: Option<TimeSpan>) -> Result<(), Refusal> {
        match (span, self.kept()) {
            (Some(span), Some(kept)) => TimeSpan::new(span.start_ms, span.end_ms, kept.duration_ms()).map(|_| ()).ok_or(Refusal::Span),
            _ => Ok(()),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Document, EditLabel};
    use crate::screen_tools::session::frame_set::{Pixel, VirtualRect};
    use crate::screen_tools::snap::editor::limits::Refusal;
    use crate::screen_tools::snap::editor::mark::{MarkKind, MarkTag, TimeSpan};
    use crate::screen_tools::snap::editor::still::StillRect;

    const INK: Pixel = Pixel { red: 255, green: 107, blue: 0 };

    fn video() -> Document {
        Document::new_video(1920, 1080, 10_000).expect("a small video")
    }

    fn text() -> MarkKind {
        MarkKind::Text { bounds: StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 }, text: "hi".to_owned(), plate: true, wrap: None }
    }

    fn ranges(document: &Document) -> Vec<(u64, u64)> {
        document.kept().expect("a video").ranges().iter().map(|range| (range.start_ms, range.end_ms)).collect()
    }

    #[test]
    fn a_video_opens_whole_and_clean_and_refuses_what_has_no_size_or_time() {
        let document = video();
        assert!(document.is_video() && !document.is_dirty() && !document.can_undo());
        assert_eq!((document.size(), ranges(&document)), ((1920, 1080), vec![(0, 10_000)]));
        assert_eq!(Document::new_video(1920, 1080, 0).unwrap_err(), Refusal::Span);
        assert_eq!(Document::new_video(0, 1080, 1000).unwrap_err(), Refusal::StillSize);
        assert_eq!(Document::new_video(8000, 8001, 1000).unwrap_err(), Refusal::StillSize);
    }

    #[test]
    fn cuts_inside_at_each_edge_and_across_two_ranges() {
        let mut document = video();
        document.cut(2000, 3000).unwrap();
        assert_eq!(ranges(&document), vec![(0, 2000), (3000, 10_000)]);
        document.cut(8000, 10_000).unwrap();
        assert_eq!(ranges(&document), vec![(0, 2000), (3000, 8000)]);
        document.cut(0, 500).unwrap();
        assert_eq!(ranges(&document), vec![(500, 2000), (3000, 8000)]);
        document.cut(1500, 3500).unwrap();
        assert_eq!(ranges(&document), vec![(500, 1500), (3500, 8000)]);
        assert_eq!(document.kept().unwrap().output_ms(), 5500);
    }

    #[test]
    fn cutting_everything_is_refused_and_changes_nothing() {
        let mut document = video();
        document.cut(1000, 2000).unwrap();
        let before = Arc::clone(document.kept().unwrap());
        assert_eq!(document.cut(0, 10_000), Err(Refusal::EmptyCut));
        assert!(Arc::ptr_eq(&before, document.kept().unwrap()));
        assert_eq!(document.undo_label(), Some(EditLabel::Cut));
        assert!(document.undo() && !document.undo(), "still one step");
    }

    #[test]
    fn a_cut_is_one_undo_step_and_dirt_follows_it() {
        let mut document = video();
        document.cut(2000, 3000).unwrap();
        assert!(document.is_dirty());
        assert_eq!((document.undo_label(), document.redo_label()), (Some(EditLabel::Cut), None));
        document.mark_saved();
        assert!(!document.is_dirty());
        document.cut(5000, 6000).unwrap();
        assert!(document.is_dirty());
        assert!(document.undo());
        assert_eq!(ranges(&document), vec![(0, 2000), (3000, 10_000)]);
        assert!(!document.is_dirty(), "back on the saved state");
        assert!(document.undo() && document.kept().unwrap().is_whole());
        assert!(document.is_dirty());
        assert_eq!(document.redo_label(), Some(EditLabel::Cut));
        assert!(document.redo() && document.redo() && !document.redo());
        assert_eq!(ranges(&document), vec![(0, 2000), (3000, 5000), (6000, 10_000)]);
    }

    #[test]
    fn a_cut_that_changes_nothing_is_no_step_and_the_marks_and_crop_ride_along() {
        let mut document = video();
        let id = document.add(text(), INK, 16.0).unwrap();
        document.set_crop(Some(VirtualRect { left: 100, top: 100, right: 700, bottom: 500 })).unwrap();
        document.mark_saved();
        document.cut(4000, 4000).unwrap();
        document.cut(0, 0).unwrap();
        assert!(!document.is_dirty() && document.undo_label() == Some(EditLabel::Cropped));
        let mark = Arc::clone(&document.marks()[0]);
        document.cut(1000, 2000).unwrap();
        assert!(Arc::ptr_eq(&mark, &document.marks()[0]), "the mark is shared, not copied");
        assert_eq!(document.crop(), Some(VirtualRect { left: 100, top: 100, right: 700, bottom: 500 }));
        document.set_crop(None).unwrap();
        assert_eq!(ranges(&document), vec![(0, 1000), (2000, 10_000)], "a crop carries the cuts");
        assert!(document.mark(id).is_some());
    }

    #[test]
    fn a_span_stays_in_source_time_through_a_cut_and_maps_onto_the_output() {
        let mut document = video();
        let span = TimeSpan::new(1000, 6000, 10_000);
        let id = document.add_with_span(text(), INK, 16.0, span).unwrap();
        document.cut(2000, 4000).unwrap();
        assert_eq!(document.mark(id).unwrap().span, span, "never rewritten by a cut");
        let kept = document.kept().unwrap();
        assert_eq!(kept.map_span(span.unwrap()), vec![TimeSpan { start_ms: 1000, end_ms: 2000 }, TimeSpan { start_ms: 2000, end_ms: 4000 }]);
        assert!(document.mark(id).unwrap().shows_at(1500) && document.mark(id).unwrap().shows_at(3000), "the mark's own time is the source's");
    }

    #[test]
    fn a_span_past_the_recording_or_empty_is_refused_over_a_video_and_not_over_a_still() {
        let mut document = video();
        let late = TimeSpan { start_ms: 9000, end_ms: 10_001 };
        let empty = TimeSpan { start_ms: 500, end_ms: 500 };
        assert_eq!(document.add_with_span(text(), INK, 16.0, Some(late)), Err(Refusal::Span));
        assert_eq!(document.add_with_span(text(), INK, 16.0, Some(empty)), Err(Refusal::Span));
        assert!(document.add_with_span(text(), INK, 16.0, TimeSpan::new(9000, 10_000, 10_000)).is_ok());
        let id = document.marks()[0].id;
        assert_eq!(document.update(&[id], EditLabel::Resized, |mark| crate::screen_tools::snap::editor::mark::Mark { span: Some(late), ..mark.clone() }), Err(Refusal::Span));
        assert_eq!(document.marks()[0].span, TimeSpan::new(9000, 10_000, 10_000));
        let mut still = Document::new(200, 100).unwrap();
        assert!(still.add_with_span(text(), INK, 16.0, Some(late)).is_ok());
    }

    #[test]
    fn a_video_crop_is_even_clamped_and_at_least_64_square() {
        let mut document = video();
        document.set_crop(Some(VirtualRect { left: 101, top: 51, right: 801, bottom: 451 })).unwrap();
        assert_eq!(document.crop(), Some(VirtualRect { left: 100, top: 50, right: 800, bottom: 450 }), "even");
        assert_eq!(document.output_area(), VirtualRect { left: 100, top: 50, right: 800, bottom: 450 });
        document.set_crop(Some(VirtualRect { left: -20, top: 0, right: 99_999, bottom: 500 })).unwrap();
        assert_eq!(document.crop(), Some(VirtualRect { left: 0, top: 0, right: 1920, bottom: 500 }), "clamped to the picture");
        let before = document.crop();
        assert_eq!(document.set_crop(Some(VirtualRect { left: 0, top: 0, right: 63, bottom: 500 })), Err(Refusal::CropTooSmall));
        assert_eq!(document.set_crop(Some(VirtualRect { left: 5000, top: 0, right: 6000, bottom: 500 })), Err(Refusal::CropTooSmall));
        assert_eq!(document.crop(), before, "a refusal changes nothing");
        document.set_crop(Some(VirtualRect { left: 0, top: 0, right: 64, bottom: 64 })).unwrap();
        assert_eq!(document.undo_label(), Some(EditLabel::Cropped));
        document.set_crop(None).unwrap();
        assert_eq!(document.crop(), None);
    }

    #[test]
    fn a_still_behaves_as_before() {
        let mut still = Document::new(200, 100).unwrap();
        assert!(!still.is_video() && still.kept().is_none());
        still.cut(0, 1000).unwrap();
        assert!(!still.can_undo() && !still.is_dirty(), "nothing to cut");
        still.set_crop(Some(VirtualRect { left: -20, top: 0, right: 100, bottom: 30 })).unwrap();
        assert_eq!(still.crop(), Some(VirtualRect { left: 0, top: 0, right: 100, bottom: 30 }), "odd and small are fine on a still");
        assert_eq!(still.set_crop(Some(VirtualRect { left: 300, top: 0, right: 400, bottom: 50 })), Err(Refusal::EmptyCrop));
        let id = still.add(text(), INK, 16.0).unwrap();
        assert!(still.kept().is_none() && still.mark(id).is_some());
        assert_eq!(still.undo_label(), Some(EditLabel::Added(MarkTag::Text)));
    }
}
