//! What an export of an edited recording writes. The kept parts, in
//! milliseconds, snap to the recorder's grid of ticks; runs that meet merge
//! and one that snaps to nothing goes. The output is the part of the picture
//! the crop keeps, each side even. Its bit rate is the source's own bits per
//! pixel per frame over the output's pixels, never above the source's rate,
//! so a crop or a cut only ever makes a file smaller; a source whose rate
//! cannot be read counts as spending what the recorder aims at for its size,
//! so the ceiling and the room it needs stay real. The marks show over
//! stretches of output, each with the same marks throughout: a stretch
//! breaks where a run starts or ends or a mark's span does, its marks are
//! those that show at the moment of the source it starts on, and stretches
//! that meet with the same marks join, across a cut too. Output time is
//! worked out on the grid in 100-nanosecond units, as the frames are
//! stamped, so a stretch starts on the frame it should however many cuts
//! lie before it.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use crate::screen_tools::session::frame_set::VirtualRect;
use crate::screen_tools::snap::editor::kept_ranges::{KeptRanges, tick_of_ms};
use crate::screen_tools::snap::editor::mark::{Mark, MarkId};
use crate::screen_tools::snap::record_timeline::tick_time;

/// Sample time units in a millisecond.
const UNITS_PER_MS: i64 = 10_000;

/// A run of ticks the export keeps: from `first` up to, not including, `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickRun {
    pub first: u64,
    pub end: u64,
}

/// A stretch of output with the same marks throughout, from `start` up to
/// `end` in 100-nanosecond units of the output; `source_ms` is a moment of
/// the source it shows, at which exactly its `marks` show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlateSpan {
    pub start: i64,
    pub end: i64,
    pub source_ms: u64,
    pub marks: Vec<MarkId>,
}

/// What an export writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportPlan {
    pub runs: Vec<TickRun>,
    /// The part of the picture kept: left, top, width and height.
    pub area: [u32; 4],
    /// The rate the encoder aims under, in bits a second.
    pub target_bits: u32,
    pub plates: Vec<PlateSpan>,
}

impl ExportPlan {
    /// The export of `kept` of a picture `picture` large, cropped to `crop`,
    /// from a source spending `source_bits` a second, with `marks` over it.
    /// None when nothing is left on the grid, or no area.
    pub fn new(kept: &KeptRanges, picture: (u32, u32), crop: Option<VirtualRect>, source_bits: u32, marks: &[Arc<Mark>]) -> Option<ExportPlan> {
        let runs = tick_runs(kept);
        let area = kept_area(picture, crop)?;
        if runs.is_empty() {
            return None;
        }
        let target_bits = target_bits(source_bits, picture, (area[2], area[3]));
        let plates = plate_spans(&runs, marks);
        Some(ExportPlan { runs, area, target_bits, plates })
    }

    /// How many ticks the output lasts.
    pub fn output_ticks(&self) -> u64 {
        self.runs.iter().map(|run| run.end - run.first).sum()
    }

    /// How long the output lasts, in 100-nanosecond units.
    pub fn output_length(&self) -> i64 {
        tick_time(self.output_ticks())
    }

    /// Each run's source stretch, from and up to, and where it starts on the
    /// output, in 100-nanosecond units.
    pub fn timed_runs(&self) -> Vec<(i64, i64, i64)> {
        timed(&self.runs)
    }
}

/// `kept`'s parts on the grid, merged where they meet.
fn tick_runs(kept: &KeptRanges) -> Vec<TickRun> {
    let mut runs: Vec<TickRun> = Vec::new();
    for range in kept.ranges() {
        let (first, end) = (tick_of_ms(range.start_ms), tick_of_ms(range.end_ms));
        if first >= end {
            continue;
        }
        match runs.last_mut() {
            Some(last) if first <= last.end => last.end = last.end.max(end),
            _ => runs.push(TickRun { first, end }),
        }
    }
    runs
}

/// The part of a picture `width` by `height` an export keeps: the crop held
/// inside the picture, else the whole of it, each side even. None when
/// nothing is left.
fn kept_area((width, height): (u32, u32), crop: Option<VirtualRect>) -> Option<[u32; 4]> {
    let whole = VirtualRect { left: 0, top: 0, right: width as i32, bottom: height as i32 };
    let area = crop.unwrap_or(whole);
    let (left, top) = (area.left.clamp(0, whole.right), area.top.clamp(0, whole.bottom));
    let (right, bottom) = (area.right.clamp(left, whole.right), area.bottom.clamp(top, whole.bottom));
    let (kept_width, kept_height) = ((right - left) as u32 & !1, (bottom - top) as u32 & !1);
    (kept_width > 0 && kept_height > 0).then_some([left as u32, top as u32, kept_width, kept_height])
}

/// The rate a source spends, in bits a second: `spent`, as read from its
/// stream, or `recorder_bits`, what the recorder aims at for its size, when
/// that cannot be read. Never below one.
pub fn source_rate(spent: Option<f64>, recorder_bits: u32) -> u32 {
    match spent {
        Some(bits) if bits >= 1.0 => bits.min(f64::from(u32::MAX)) as u32,
        _ => recorder_bits.max(1),
    }
}

/// The rate an output `output` large aims under: the source's bits per
/// pixel over the output's pixels, at most the source's rate, at least one.
fn target_bits(source_bits: u32, (width, height): (u32, u32), (output_width, output_height): (u32, u32)) -> u32 {
    let source_pixels = (u128::from(width) * u128::from(height)).max(1);
    let output_pixels = u128::from(output_width) * u128::from(output_height);
    let bits = (u128::from(source_bits) * output_pixels / source_pixels).min(u128::from(source_bits));
    (bits as u32).max(1)
}

/// Each run's source stretch and output start, in 100-nanosecond units.
fn timed(runs: &[TickRun]) -> Vec<(i64, i64, i64)> {
    let mut before = 0;
    runs.iter()
        .map(|run| {
            let timed = (tick_time(run.first), tick_time(run.end), tick_time(before));
            before += run.end - run.first;
            timed
        })
        .collect()
}

/// The stretches of output over which `marks` show, each with the same
/// marks throughout; none where no mark shows.
fn plate_spans(runs: &[TickRun], marks: &[Arc<Mark>]) -> Vec<PlateSpan> {
    let mut spans: Vec<PlateSpan> = Vec::new();
    for (start, end, output) in timed(runs) {
        let mut edges = vec![start, end];
        let span_edges = marks.iter().filter_map(|mark| mark.span).flat_map(|span| [span.start_ms, span.end_ms]);
        edges.extend(span_edges.map(|ms| ms as i64 * UNITS_PER_MS).filter(|at| start < *at && *at < end));
        edges.sort_unstable();
        edges.dedup();
        for pair in edges.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            // A mark shows from its start's millisecond up to its end's, so the
            // millisecond `from` falls in says which show over the stretch.
            let source_ms = (from / UNITS_PER_MS) as u64;
            let shown: Vec<MarkId> = marks.iter().filter(|mark| mark.shows_at(source_ms)).map(|mark| mark.id).collect();
            if shown.is_empty() {
                continue;
            }
            let (output_from, output_to) = (output + from - start, output + to - start);
            match spans.last_mut() {
                Some(last) if last.end == output_from && last.marks == shown => last.end = output_to,
                _ => spans.push(PlateSpan { start: output_from, end: output_to, source_ms, marks: shown }),
            }
        }
    }
    spans
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::export_space::export_estimate;
    use super::{ExportPlan, PlateSpan, TickRun, kept_area, source_rate, target_bits};
    use crate::screen_tools::session::frame_set::{Pixel, VirtualRect};
    use crate::screen_tools::snap::editor::kept_ranges::KeptRanges;
    use crate::screen_tools::snap::editor::mark::{Mark, MarkId, MarkKind, TimeSpan};
    use crate::screen_tools::snap::editor::still::StillRect;
    use crate::screen_tools::snap::record_timeline::tick_time;

    const PICTURE: (u32, u32) = (1920, 1080);
    const SOURCE_BITS: u32 = 6_000_000;

    fn text(id: u32, span: Option<(u64, u64)>) -> Arc<Mark> {
        let kind = MarkKind::Text { bounds: StillRect { left: 0.0, top: 0.0, right: 50.0, bottom: 20.0 }, text: "a".to_owned(), plate: true, wrap: None };
        let mut mark = Mark::new(MarkId(id), kind, Pixel { red: 1, green: 2, blue: 3 }, 16.0);
        mark.span = span.map(|(start_ms, end_ms)| TimeSpan { start_ms, end_ms });
        Arc::new(mark)
    }

    fn kept(cuts: &[(u64, u64)]) -> KeptRanges {
        cuts.iter().fold(KeptRanges::whole(10_000).expect("a recording"), |kept, &(from, to)| kept.cut(from, to).expect("a cut"))
    }

    fn plan(cuts: &[(u64, u64)], marks: &[Arc<Mark>]) -> ExportPlan {
        ExportPlan::new(&kept(cuts), PICTURE, None, SOURCE_BITS, marks).expect("something to export")
    }

    #[test]
    fn the_kept_parts_snap_to_the_grid_and_parts_that_meet_merge() {
        assert_eq!(plan(&[], &[]).runs, [TickRun { first: 0, end: 300 }]);
        let cut = plan(&[(1010, 2000)], &[]);
        assert_eq!(cut.runs, [TickRun { first: 0, end: 30 }, TickRun { first: 60, end: 300 }], "1010 ms is nearest tick 30");
        assert_eq!(cut.output_ticks(), 270);
        assert_eq!(cut.timed_runs()[1], (tick_time(60), tick_time(300), tick_time(30)), "the second run starts where the first ends");
        let tiny = plan(&[(1000, 1010)], &[]);
        assert_eq!(tiny.runs, [TickRun { first: 0, end: 300 }], "a cut shorter than a tick snaps to nothing and the parts meet");
        let sliver = ExportPlan::new(&kept(&[(0, 9990)]), PICTURE, None, SOURCE_BITS, &[]);
        assert_eq!(sliver, None, "ten milliseconds kept snap to no tick");
    }

    #[test]
    fn the_bit_rate_is_never_above_the_source_and_a_crop_only_lowers_it() {
        assert_eq!(target_bits(SOURCE_BITS, PICTURE, PICTURE), SOURCE_BITS);
        assert_eq!(target_bits(SOURCE_BITS, PICTURE, (960, 540)), SOURCE_BITS / 4);
        assert_eq!(target_bits(SOURCE_BITS, PICTURE, (3840, 2160)), SOURCE_BITS, "capped at the source");
        assert_eq!(target_bits(0, PICTURE, PICTURE), 1);
        let whole = plan(&[], &[]);
        assert_eq!(plan(&[(1000, 5000)], &[]).target_bits, whole.target_bits, "a cut keeps the rate and shortens the file");
        let crop = VirtualRect { left: 100, top: 100, right: 1060, bottom: 640 };
        let cropped = ExportPlan::new(&kept(&[]), PICTURE, Some(crop), SOURCE_BITS, &[]).expect("a crop");
        assert_eq!((cropped.area, cropped.target_bits), ([100, 100, 960, 540], SOURCE_BITS / 4));
    }

    #[test]
    fn a_source_whose_rate_cannot_be_read_aims_at_the_recorder_s_rate_for_the_output() {
        // What the recorder aims at for 1920 x 1080 at 30 frames a second.
        let recorder = 6_220_800;
        assert_eq!(source_rate(Some(4_500_000.4), recorder), 4_500_000, "a rate read is kept");
        assert_eq!(source_rate(None, recorder), recorder);
        assert_eq!(source_rate(Some(0.0), recorder), recorder, "a stream read as spending nothing");
        assert_eq!(source_rate(Some(f64::NAN), recorder), recorder);
        assert_eq!(source_rate(Some(1e12), recorder), u32::MAX, "held to what the encoder takes");
        assert_eq!(source_rate(None, 0), 1);
        let crop = VirtualRect { left: 0, top: 0, right: 960, bottom: 540 };
        let cropped = ExportPlan::new(&kept(&[]), PICTURE, Some(crop), source_rate(None, recorder), &[]).expect("a crop");
        assert_eq!(cropped.target_bits, recorder / 4, "the recorder's rate for the output's size");
        let estimate = export_estimate((cropped.output_length() / 10_000) as u64, cropped.target_bits);
        assert_eq!(estimate, 2_332_800, "ten seconds at that rate, and a fifth");
    }

    #[test]
    fn the_area_is_the_crop_inside_the_picture_with_even_sides() {
        assert_eq!(kept_area(PICTURE, None), Some([0, 0, 1920, 1080]));
        assert_eq!(kept_area((1915, 1075), None), Some([0, 0, 1914, 1074]), "odd sides go even");
        let past = VirtualRect { left: -10, top: 1000, right: 3000, bottom: 1200 };
        assert_eq!(kept_area(PICTURE, Some(past)), Some([0, 1000, 1920, 80]));
        assert_eq!(kept_area(PICTURE, Some(VirtualRect { left: 2000, top: 0, right: 2100, bottom: 10 })), None);
    }

    #[test]
    fn a_stretch_breaks_at_span_edges_and_a_mark_with_no_span_shows_throughout() {
        let plan = plan(&[], &[text(1, Some((1000, 2500))), text(2, None)]);
        let spans: Vec<(i64, i64, Vec<u32>)> = plan.plates.iter().map(|span| (span.start, span.end, span.marks.iter().map(|id| id.0).collect())).collect();
        assert_eq!(
            spans,
            [
                (0, 10_000_000, vec![2]),
                (10_000_000, 25_000_000, vec![1, 2]),
                (25_000_000, tick_time(300), vec![2]),
            ]
        );
        assert_eq!(plan.plates[1].source_ms, 1000);
    }

    #[test]
    fn a_span_across_a_cut_shows_on_both_pieces_as_one_stretch_and_one_inside_a_cut_not_at_all() {
        let across = plan(&[(2000, 4000)], &[text(1, Some((1000, 6000))), text(2, Some((2500, 3500)))]);
        let start = 10_000_000;
        let end = tick_time(60) + 60_000_000 - tick_time(120);
        assert_eq!(across.plates, [PlateSpan { start, end, source_ms: 1000, marks: vec![MarkId(1)] }]);
    }

    #[test]
    fn a_stretch_starting_inside_a_frame_is_placed_on_the_output_past_the_cuts() {
        let plan = plan(&[(500, 1000), (3000, 3500)], &[text(1, Some((4010, 4500)))]);
        // Two cuts of 15 ticks each lie before 4010 ms of the source.
        let shift = tick_time(30);
        assert_eq!((plan.plates[0].start, plan.plates[0].end), (40_100_000 - shift, 45_000_000 - shift));
    }
}
