//! Where the timeline bar's parts sit and how a time maps to a place: the
//! 70 DIP timeline is a 16 DIP ruler, a 26 DIP bar that shows the recording's
//! whole length, a 14 DIP lane of text spans under it and a 14 DIP lane of
//! hide spans under that. Time maps linearly to the bar's width, in source
//! time. The ruler's ticks, the gaps the cuts leave and the chips of the marks
//! that have a span are laid out here as pure data; `timeline_draw` paints
//! them.

// -- Crate Imports --
use crate::render::LogicalRect;
use crate::screen_tools::{Document, KeptRanges, MarkId, MarkKind, MarkTag, TimeSpan};

pub const RULER_HEIGHT: f32 = 16.0;
pub const BAR_HEIGHT: f32 = 26.0;
pub const LANE_HEIGHT: f32 = 14.0;
pub const TIMELINE_HEIGHT: f32 = RULER_HEIGHT + BAR_HEIGHT + LANE_HEIGHT * 2.0;
/// The selected range's grab handles: their width, and where they start under
/// the timeline's top and how tall they are.
const RANGE_HANDLE_WIDTH: f32 = 8.0;
const RANGE_HANDLE_TOP: f32 = 12.0;
const RANGE_HANDLE_HEIGHT: f32 = 34.0;
/// The least a label's major tick may be from the next, so labels never touch.
const MAJOR_ROOM: f32 = 64.0;
/// The narrowest a chip is drawn, so a short span is still there to see.
const CHIP_LEAST: f32 = 6.0;
/// The major and minor tick steps, in milliseconds, from the finest.
const STEPS: [(u64, u64); 13] = [
    (1_000, 200),
    (2_000, 500),
    (5_000, 1_000),
    (10_000, 2_000),
    (15_000, 5_000),
    (30_000, 5_000),
    (60_000, 10_000),
    (120_000, 30_000),
    (300_000, 60_000),
    (600_000, 120_000),
    (900_000, 300_000),
    (1_800_000, 300_000),
    (3_600_000, 600_000),
];

/// The timeline over a recording of `duration_ms`, in `area`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub area: LogicalRect,
    pub duration_ms: u64,
}

/// One tick of the ruler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerTick {
    pub x: f32,
    pub ms: u64,
    /// Longer, and labelled.
    pub major: bool,
}

/// What a chip is: a text mark's, on the text lane, or a hide's of either
/// kind, on the hide lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipKind {
    Text,
    Solid,
    Mosaic,
}

/// One mark's chip in its lane.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipBox {
    pub id: MarkId,
    pub kind: ChipKind,
    pub bounds: LogicalRect,
    pub selected: bool,
    pub text: String,
}

impl Timeline {
    pub fn new(area: LogicalRect, duration_ms: u64) -> Timeline {
        Timeline { area, duration_ms }
    }

    /// Where `ms` of the source falls across the bar, held to its ends.
    pub fn x_of(&self, ms: u64) -> f32 {
        let share = ms.min(self.duration_ms) as f64 / self.duration_ms.max(1) as f64;
        self.area.left + (f64::from(self.area.width()) * share) as f32
    }

    /// The time of the source `x` falls on, held to the bar's ends: the
    /// inverse of `x_of`.
    pub fn ms_at(&self, x: f32) -> u64 {
        let share = (f64::from(x - self.area.left) / f64::from(self.area.width()).max(1.0)).clamp(0.0, 1.0);
        (share * self.duration_ms as f64).round() as u64
    }

    pub fn ruler(&self) -> LogicalRect {
        LogicalRect { bottom: self.area.top + RULER_HEIGHT, ..self.area }
    }

    /// The bar the whole recording lies on, the cuts' gaps drawn in it.
    pub fn bar(&self) -> LogicalRect {
        LogicalRect { top: self.area.top + RULER_HEIGHT, bottom: self.area.top + RULER_HEIGHT + BAR_HEIGHT, ..self.area }
    }

    /// The lane of text spans, under the bar.
    pub fn lane(&self) -> LogicalRect {
        let top = self.area.top + RULER_HEIGHT + BAR_HEIGHT;
        LogicalRect { top, bottom: top + LANE_HEIGHT, ..self.area }
    }

    /// The lane of hide spans, under the text lane.
    pub fn hide_lane(&self) -> LogicalRect {
        let lane = self.lane();
        LogicalRect { top: lane.bottom, bottom: lane.bottom + LANE_HEIGHT, ..self.area }
    }

    /// `span` across `row`'s height.
    pub fn span_rect(&self, span: TimeSpan, row: LogicalRect) -> LogicalRect {
        LogicalRect { left: self.x_of(span.start_ms), right: self.x_of(span.end_ms), ..row }
    }

    /// The selected range: the ruler and the bar, from `from` to `to`.
    pub fn range_rect(&self, (from, to): (u64, u64)) -> LogicalRect {
        LogicalRect { left: self.x_of(from), right: self.x_of(to), bottom: self.bar().bottom, ..self.area }
    }

    /// The two grab handles of the selected range: each 8 DIPs wide and
    /// centred on its edge, from 12 under the timeline's top to 46, a little
    /// into the lane.
    pub fn range_handles(&self, (from, to): (u64, u64)) -> [LogicalRect; 2] {
        let reach = RANGE_HANDLE_WIDTH / 2.0;
        [self.x_of(from), self.x_of(to)].map(|x| LogicalRect {
            left: x - reach,
            right: x + reach,
            top: self.area.top + RANGE_HANDLE_TOP,
            bottom: self.area.top + RANGE_HANDLE_TOP + RANGE_HANDLE_HEIGHT,
        })
    }

    /// The ruler's ticks: a labelled one at each major step, shorter ones at
    /// each minor step between. The major step is the finest that keeps two
    /// labels 64 DIPs apart.
    pub fn ruler_ticks(&self) -> Vec<RulerTick> {
        let per_ms = f64::from(self.area.width()) / self.duration_ms.max(1) as f64;
        let (major, minor) =
            STEPS.iter().copied().find(|(major, _)| *major as f64 * per_ms >= f64::from(MAJOR_ROOM)).unwrap_or(STEPS[STEPS.len() - 1]);
        (0..=self.duration_ms / minor)
            .map(|index| index * minor)
            .map(|ms| RulerTick { x: self.x_of(ms), ms, major: ms % major == 0 })
            .collect()
    }

    /// The chips of the marks that have a span, the later mark over the
    /// earlier and the selected ones in front of all. The chip of the mark
    /// whose end is being pulled lies over `pulled`'s span. A hide's chip lies
    /// on the hide lane and every other mark's on the text lane.
    pub fn chips(&self, document: &Document, selection: &[MarkId], pulled: Option<(MarkId, TimeSpan)>) -> Vec<ChipBox> {
        let mut chips: Vec<ChipBox> = document
            .marks()
            .iter()
            .filter_map(|mark| {
                let span = pulled.filter(|(id, _)| *id == mark.id).map_or(mark.span, |(_, span)| Some(span))?;
                let kind = match mark.tag() {
                    MarkTag::Solid => ChipKind::Solid,
                    MarkTag::Mosaic => ChipKind::Mosaic,
                    _ => ChipKind::Text,
                };
                let mut bounds = self.span_rect(span, if kind == ChipKind::Text { self.lane() } else { self.hide_lane() });
                bounds.right = bounds.right.max(bounds.left + CHIP_LEAST);
                let text = match &mark.kind {
                    MarkKind::Text { text, .. } => text.split_whitespace().collect::<Vec<_>>().join(" "),
                    _ => String::new(),
                };
                Some(ChipBox { id: mark.id, kind, bounds, selected: selection.contains(&mark.id), text })
            })
            .collect();
        chips.sort_by_key(|chip| chip.selected);
        chips
    }
}

/// The stretches of the source the cuts took out: before the first kept
/// part, between two and after the last.
pub fn gaps(kept: &KeptRanges) -> Vec<TimeSpan> {
    let mut gaps = Vec::new();
    let mut from = 0;
    for range in kept.ranges() {
        if range.start_ms > from {
            gaps.push(TimeSpan { start_ms: from, end_ms: range.start_ms });
        }
        from = range.end_ms;
    }
    if from < kept.duration_ms() {
        gaps.push(TimeSpan { start_ms: from, end_ms: kept.duration_ms() });
    }
    gaps
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChipKind, TIMELINE_HEIGHT, Timeline, gaps};
    use crate::render::LogicalRect;
    use crate::screen_tools::{Document, KeptRanges, MarkKind, Pixel, StillRect, TimeSpan};

    const INK: Pixel = Pixel { red: 255, green: 140, blue: 40 };

    fn area(width: f32) -> LogicalRect {
        LogicalRect { left: 69.0, top: 100.0, right: 69.0 + width, bottom: 100.0 + TIMELINE_HEIGHT }
    }

    fn text(words: &str) -> MarkKind {
        MarkKind::Text { bounds: StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 }, text: words.to_owned(), plate: true, wrap: None }
    }

    fn span(start_ms: u64, end_ms: u64) -> TimeSpan {
        TimeSpan { start_ms, end_ms }
    }

    #[test]
    fn time_maps_linearly_across_the_bar_and_is_held_to_its_ends() {
        let timeline = Timeline::new(area(1000.0), 100_000);
        assert_eq!((timeline.x_of(0), timeline.x_of(50_000), timeline.x_of(100_000)), (69.0, 569.0, 1069.0));
        assert_eq!(timeline.x_of(250_000), 1069.0, "past the end is the end");
        assert_eq!(timeline.x_of(1_000), 79.0);
    }

    #[test]
    fn the_bar_is_a_ruler_of_16_a_bar_of_26_and_two_lanes_of_14() {
        let timeline = Timeline::new(area(500.0), 10_000);
        assert_eq!(TIMELINE_HEIGHT, 70.0);
        assert_eq!((timeline.ruler().top, timeline.ruler().bottom), (100.0, 116.0));
        assert_eq!((timeline.bar().top, timeline.bar().bottom), (116.0, 142.0));
        assert_eq!((timeline.lane().top, timeline.lane().bottom), (142.0, 156.0));
        assert_eq!((timeline.hide_lane().top, timeline.hide_lane().bottom), (156.0, 170.0), "the hide lane ends at the timeline's foot");
        assert_eq!(timeline.hide_lane().bottom, timeline.area.bottom);
        let range = timeline.range_rect((2_000, 4_000));
        assert_eq!((range.top, range.bottom, range.left, range.right), (100.0, 142.0, 169.0, 269.0), "ruler and bar, not the lane");
        let [start, end] = timeline.range_handles((2_000, 4_000));
        assert_eq!((start.left, start.right, end.left, end.right), (165.0, 173.0, 265.0, 273.0), "8 wide, centred on the edges");
        assert_eq!((start.top, start.bottom), (112.0, 146.0), "12 under the top, 34 tall");
    }

    #[test]
    fn the_ruler_labels_every_15_seconds_with_a_tick_every_5_on_a_clip_of_three_minutes() {
        let timeline = Timeline::new(area(1100.0), 185_000);
        let ticks = timeline.ruler_ticks();
        assert_eq!(ticks.len(), 38, "0 to 185 s in steps of 5");
        let majors: Vec<u64> = ticks.iter().filter(|tick| tick.major).map(|tick| tick.ms / 1000).collect();
        assert_eq!(majors, [0, 15, 30, 45, 60, 75, 90, 105, 120, 135, 150, 165, 180]);
        assert_eq!(ticks[1].x, timeline.x_of(5_000));
    }

    #[test]
    fn labels_never_sit_closer_than_64_and_a_long_clip_takes_a_coarser_step() {
        for (width, duration) in [(500.0, 10_000), (1100.0, 185_000), (700.0, 3_600_000), (300.0, 60_000)] {
            let timeline = Timeline::new(area(width), duration);
            let majors: Vec<f32> = timeline.ruler_ticks().iter().filter(|tick| tick.major).map(|tick| tick.x).collect();
            for pair in majors.windows(2) {
                assert!(pair[1] - pair[0] >= 63.9, "{width} over {duration} ms: {pair:?}");
            }
        }
        let hour = Timeline::new(area(700.0), 3_600_000).ruler_ticks();
        assert!(hour.iter().filter(|tick| tick.major).count() < 12, "an hour in 700 DIPs is not labelled by the second");
    }

    #[test]
    fn the_gaps_are_what_the_cuts_took_out_at_the_start_between_and_at_the_end() {
        let whole = KeptRanges::whole(10_000).expect("a recording");
        assert!(gaps(&whole).is_empty());
        let cut = whole.cut(2_000, 3_000).and_then(|kept| kept.cut(0, 500)).and_then(|kept| kept.cut(9_000, 10_000)).expect("cuts");
        assert_eq!(gaps(&cut), [span(0, 500), span(2_000, 3_000), span(9_000, 10_000)]);
    }

    #[test]
    fn a_marks_chip_lies_in_the_lane_over_its_span_and_only_a_mark_with_a_span_has_one() {
        let mut document = Document::new_video(1920, 1080, 100_000).expect("a video");
        let timeline = Timeline::new(area(1000.0), 100_000);
        document.add(text("always"), INK, 16.0).expect("a mark");
        let id = document.add_with_span(text("Pick CSV,\nthen click Export"), INK, 16.0, Some(span(10_000, 20_000))).expect("a mark");
        let chips = timeline.chips(&document, &[], None);
        assert_eq!(chips.len(), 1);
        assert_eq!((chips[0].id, chips[0].text.as_str(), chips[0].selected), (id, "Pick CSV, then click Export", false));
        assert_eq!(chips[0].bounds, LogicalRect { left: 169.0, top: 142.0, right: 269.0, bottom: 156.0 });
    }

    #[test]
    fn a_hide_s_chip_lies_on_the_hide_lane_keyed_by_its_kind_and_the_text_lane_has_none() {
        let mut document = Document::new_video(1920, 1080, 100_000).expect("a video");
        let timeline = Timeline::new(area(1000.0), 100_000);
        let bounds = StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 };
        let words = document.add_with_span(text("hello"), INK, 16.0, Some(span(10_000, 20_000))).expect("a mark");
        let solid = document.add_with_span(MarkKind::Solid { bounds }, INK, 1.0, Some(span(10_000, 20_000))).expect("a mark");
        let mosaic = document.add_with_span(MarkKind::Mosaic { bounds, block: 20 }, INK, 1.0, Some(span(30_000, 50_000))).expect("a mark");
        let chips = timeline.chips(&document, &[solid], None);
        let of = |id| chips.iter().find(|chip| chip.id == id).expect("a chip");
        assert_eq!((of(words).kind, of(solid).kind, of(mosaic).kind), (ChipKind::Text, ChipKind::Solid, ChipKind::Mosaic));
        assert_eq!((of(words).bounds.top, of(words).bounds.bottom), (142.0, 156.0));
        assert_eq!((of(solid).bounds.top, of(solid).bounds.bottom), (156.0, 170.0));
        assert_eq!((of(mosaic).bounds.left, of(mosaic).bounds.right), (369.0, 569.0), "source time, as a text chip's");
        assert!(of(solid).selected && of(solid).text.is_empty());
        let on_text = chips.iter().filter(|chip| chip.bounds.top == timeline.lane().top).count();
        assert_eq!((on_text, chips.len() - on_text), (1, 2), "no hide on the text lane, no text on the hide lane");
        let pulled = timeline.chips(&document, &[], Some((mosaic, span(30_000, 100_000))));
        assert_eq!(pulled.iter().find(|chip| chip.id == mosaic).map(|chip| chip.bounds.right), Some(1069.0));
    }

    #[test]
    fn a_later_chip_lies_over_an_earlier_one_and_the_selected_one_is_in_front_of_all() {
        let mut document = Document::new_video(1920, 1080, 100_000).expect("a video");
        let timeline = Timeline::new(area(1000.0), 100_000);
        let ids: Vec<_> = [(10_000, 30_000), (20_000, 40_000), (25_000, 50_000)]
            .into_iter()
            .map(|(from, to)| document.add_with_span(text("x"), INK, 16.0, Some(span(from, to))).expect("a mark"))
            .collect();
        let order = |selection: &[_]| timeline.chips(&document, selection, None).iter().map(|chip| chip.id).collect::<Vec<_>>();
        assert_eq!(order(&[]), ids, "the document's order: the later on top");
        assert_eq!(order(&[ids[0]]), [ids[1], ids[2], ids[0]], "the selected one comes to the front");
        let chips = timeline.chips(&document, &[ids[1]], None);
        assert!(chips.last().is_some_and(|chip| chip.id == ids[1] && chip.selected));
    }

    #[test]
    fn a_very_short_span_still_draws_a_chip_wide_enough_to_see() {
        let mut document = Document::new_video(1920, 1080, 3_600_000).expect("a video");
        document.add_with_span(text("x"), INK, 16.0, Some(span(1_000, 1_100))).expect("a mark");
        let chip = &Timeline::new(area(500.0), 3_600_000).chips(&document, &[], None)[0];
        assert!(chip.bounds.width() >= 6.0, "{:?}", chip.bounds);
    }

    #[test]
    fn a_place_maps_back_to_its_time_held_to_the_bar_and_a_pulled_chip_lies_over_its_new_span() {
        let timeline = Timeline::new(area(1000.0), 100_000);
        assert_eq!((timeline.ms_at(69.0), timeline.ms_at(569.0), timeline.ms_at(1069.0)), (0, 50_000, 100_000));
        assert_eq!((timeline.ms_at(-50.0), timeline.ms_at(9_999.0)), (0, 100_000), "beyond the bar is its end");
        for ms in [0, 1_000, 33_333, 99_000] {
            assert!(timeline.ms_at(timeline.x_of(ms)).abs_diff(ms) <= 100, "{ms}: one DIP is 100 ms here");
        }
        let mut document = Document::new_video(1920, 1080, 100_000).expect("a video");
        let id = document.add_with_span(text("x"), INK, 16.0, Some(span(10_000, 20_000))).expect("a mark");
        let pulled = timeline.chips(&document, &[id], Some((id, span(10_000, 40_000))));
        assert_eq!((pulled[0].bounds.left, pulled[0].bounds.right), (169.0, 469.0));
    }
}
