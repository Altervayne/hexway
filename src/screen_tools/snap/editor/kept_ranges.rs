//! The parts of a recording an edit keeps, in milliseconds of the source:
//! sorted, apart from one another, none empty, at least one. A cut removes a
//! stretch (a trim is a cut at an edge) and gives a new value, so a document's
//! states share what they did not change. Source time and output time meet
//! here: the output is the kept parts laid end to end. Text spans stay in
//! source time and are mapped through the ranges only when something needs
//! them on the output. Edges stay in milliseconds; the recorder's grid of
//! ticks is for the caller to snap to, with `snap_ms`.

// -- Crate Imports --
use super::limits::Refusal;
use super::mark::TimeSpan;
use crate::screen_tools::snap::record_timeline::{FRAMES_PER_SECOND, tick_time};

/// Sample time units in a millisecond.
const UNITS_PER_MS: i64 = 10_000;

const MS_PER_SECOND: u64 = 1000;

/// The source time of `tick` on the recorder's grid, in whole milliseconds,
/// rounded down.
pub fn ms_of_tick(tick: u64) -> u64 {
    (tick_time(tick) / UNITS_PER_MS) as u64
}

/// The tick of the grid nearest to `ms`.
pub fn tick_of_ms(ms: u64) -> u64 {
    ms.saturating_mul(u64::from(FRAMES_PER_SECOND)).saturating_add(MS_PER_SECOND / 2) / MS_PER_SECOND
}

/// `ms` moved to the nearest tick of the grid. A time on the grid stays.
pub fn snap_ms(ms: u64) -> u64 {
    ms_of_tick(tick_of_ms(ms))
}

/// The kept parts of a recording of `duration_ms`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRanges {
    duration_ms: u64,
    ranges: Vec<TimeSpan>,
}

impl KeptRanges {
    /// A recording kept whole; none for one with no time.
    pub fn whole(duration_ms: u64) -> Option<KeptRanges> {
        let whole = TimeSpan::new(0, duration_ms, duration_ms)?;
        Some(KeptRanges { duration_ms, ranges: vec![whole] })
    }

    /// The source's length, which no cut changes.
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    /// The kept parts, in source time.
    pub fn ranges(&self) -> &[TimeSpan] {
        &self.ranges
    }

    /// Whether nothing has been cut.
    pub fn is_whole(&self) -> bool {
        self.ranges.len() == 1 && self.ranges[0].start_ms == 0 && self.ranges[0].end_ms == self.duration_ms
    }

    /// How long the output lasts: the kept parts together.
    pub fn output_ms(&self) -> u64 {
        self.ranges.iter().map(|range| range.end_ms - range.start_ms).sum()
    }

    /// The ranges with the stretch from `in_ms` up to `out_ms` of the source
    /// taken out. A stretch with nothing in it, or already cut, gives the
    /// same ranges; one covering everything kept is `Refusal::EmptyCut`.
    pub fn cut(&self, in_ms: u64, out_ms: u64) -> Result<KeptRanges, Refusal> {
        let out_ms = out_ms.min(self.duration_ms);
        if in_ms >= out_ms {
            return Ok(self.clone());
        }
        let mut ranges = Vec::with_capacity(self.ranges.len() + 1);
        for range in &self.ranges {
            if range.end_ms <= in_ms || range.start_ms >= out_ms {
                ranges.push(*range);
                continue;
            }
            if range.start_ms < in_ms {
                ranges.push(TimeSpan { start_ms: range.start_ms, end_ms: in_ms });
            }
            if range.end_ms > out_ms {
                ranges.push(TimeSpan { start_ms: out_ms, end_ms: range.end_ms });
            }
        }
        if ranges.is_empty() {
            return Err(Refusal::EmptyCut);
        }
        Ok(KeptRanges { duration_ms: self.duration_ms, ranges })
    }

    /// Where `source` falls on the output, or none inside a cut. The end of
    /// the last kept part is the end of the output.
    pub fn to_output(&self, source: u64) -> Option<u64> {
        let mut before = 0;
        for range in &self.ranges {
            if source >= range.start_ms && source < range.end_ms {
                return Some(before + source - range.start_ms);
            }
            before += range.end_ms - range.start_ms;
        }
        self.ranges.last().filter(|last| last.end_ms == source).map(|_| before)
    }

    /// The source time of `output`; the end of the source's last kept part
    /// for a time at or past the output's end.
    pub fn to_source(&self, output: u64) -> u64 {
        let mut before = 0;
        for range in &self.ranges {
            let length = range.end_ms - range.start_ms;
            if output < before + length {
                return range.start_ms + output - before;
            }
            before += length;
        }
        self.ranges.last().map_or(0, |last| last.end_ms)
    }

    /// The output time `span` of the source shows in: a piece for each kept
    /// part it meets, none when it lies wholly inside a cut.
    pub fn map_span(&self, span: TimeSpan) -> Vec<TimeSpan> {
        let mut before = 0;
        let mut pieces = Vec::new();
        for range in &self.ranges {
            let (start, end) = (span.start_ms.max(range.start_ms), span.end_ms.min(range.end_ms));
            if start < end {
                pieces.push(TimeSpan { start_ms: before + start - range.start_ms, end_ms: before + end - range.start_ms });
            }
            before += range.end_ms - range.start_ms;
        }
        pieces
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KeptRanges, TimeSpan, ms_of_tick, snap_ms, tick_of_ms};
    use crate::screen_tools::snap::editor::limits::Refusal;

    fn span(start_ms: u64, end_ms: u64) -> TimeSpan {
        TimeSpan { start_ms, end_ms }
    }

    fn kept(parts: &[(u64, u64)]) -> KeptRanges {
        KeptRanges { duration_ms: 10_000, ranges: parts.iter().map(|part| span(part.0, part.1)).collect() }
    }

    fn whole() -> KeptRanges {
        KeptRanges::whole(10_000).expect("a recording with time")
    }

    #[test]
    fn a_recording_starts_whole_and_one_with_no_time_has_nothing_to_keep() {
        assert!(KeptRanges::whole(0).is_none());
        let start = whole();
        assert!(start.is_whole());
        assert_eq!((start.ranges(), start.output_ms(), start.duration_ms()), (&[span(0, 10_000)][..], 10_000, 10_000));
    }

    #[test]
    fn a_cut_inside_splits_a_range_in_two() {
        let cut = whole().cut(2000, 3500).unwrap();
        assert_eq!(cut, kept(&[(0, 2000), (3500, 10_000)]));
        assert_eq!(cut.output_ms(), 8500);
        assert!(!cut.is_whole());
    }

    #[test]
    fn a_trim_is_a_cut_at_an_edge() {
        assert_eq!(whole().cut(0, 1500).unwrap(), kept(&[(1500, 10_000)]));
        assert_eq!(whole().cut(8000, 10_000).unwrap(), kept(&[(0, 8000)]));
        assert_eq!(whole().cut(8000, 99_999).unwrap(), kept(&[(0, 8000)]), "an end past the source is the end");
    }

    #[test]
    fn a_cut_across_two_ranges_takes_the_edges_and_swallows_what_lies_between() {
        let start = kept(&[(0, 2000), (3000, 5000), (6000, 10_000)]);
        assert_eq!(start.cut(1500, 6500).unwrap(), kept(&[(0, 1500), (6500, 10_000)]));
        assert_eq!(start.cut(2000, 6000).unwrap(), kept(&[(0, 2000), (6000, 10_000)]), "exactly the middle one");
        assert_eq!(start.cut(2500, 2800).unwrap(), start, "a stretch already cut changes nothing");
        assert_eq!(start.cut(4000, 4000).unwrap(), start, "no stretch changes nothing");
        assert_eq!(start.cut(5000, 4000).unwrap(), start, "a backwards stretch changes nothing");
    }

    #[test]
    fn cutting_everything_kept_is_refused_and_the_ranges_stay() {
        let start = kept(&[(1000, 2000), (3000, 4000)]);
        assert_eq!(start.cut(0, 10_000), Err(Refusal::EmptyCut));
        assert_eq!(start.cut(1000, 4000), Err(Refusal::EmptyCut));
        assert_eq!(whole().cut(0, 10_000), Err(Refusal::EmptyCut));
        assert_eq!(whole().cut(0, u64::MAX), Err(Refusal::EmptyCut));
        assert_eq!(start, kept(&[(1000, 2000), (3000, 4000)]));
        assert!(start.cut(1000, 3999).is_ok(), "one millisecond left is a recording");
    }

    #[test]
    fn source_and_output_time_meet_across_a_cut() {
        let cut = kept(&[(0, 2000), (3500, 10_000)]);
        assert_eq!((cut.to_output(0), cut.to_output(1999), cut.to_output(2000), cut.to_output(3499)), (Some(0), Some(1999), None, None));
        assert_eq!((cut.to_output(3500), cut.to_output(4000), cut.to_output(10_000), cut.to_output(10_001)), (Some(2000), Some(2500), Some(8500), None));
        assert_eq!((cut.to_source(0), cut.to_source(1999), cut.to_source(2000), cut.to_source(2500)), (0, 1999, 3500, 4000));
        assert_eq!((cut.to_source(8499), cut.to_source(8500), cut.to_source(u64::MAX)), (9999, 10_000, 10_000));
        for output in [0, 1, 1999, 2000, 5000, 8499] {
            assert_eq!(cut.to_output(cut.to_source(output)), Some(output), "round trip at {output}");
        }
    }

    #[test]
    fn a_span_across_a_cut_shows_on_each_kept_piece_and_one_inside_it_is_dropped() {
        let cut = kept(&[(0, 2000), (3500, 10_000)]);
        assert_eq!(cut.map_span(span(1000, 4000)), vec![span(1000, 2000), span(2000, 2500)], "across the cut");
        assert_eq!(cut.map_span(span(2200, 3300)), Vec::<TimeSpan>::new(), "wholly inside the cut");
        assert_eq!(cut.map_span(span(500, 1500)), vec![span(500, 1500)], "wholly inside a kept part");
        assert_eq!(cut.map_span(span(4000, 5000)), vec![span(2500, 3500)], "after the cut");
        assert_eq!(cut.map_span(span(2000, 3500)), Vec::<TimeSpan>::new(), "exactly the cut");
        let two = kept(&[(0, 1000), (2000, 3000), (4000, 5000)]);
        assert_eq!(two.map_span(span(500, 4500)), vec![span(500, 1000), span(1000, 2000), span(2000, 2500)], "across two cuts");
    }

    #[test]
    fn snapping_lands_on_the_recorder_s_grid_and_a_time_on_it_stays() {
        assert_eq!((tick_of_ms(0), tick_of_ms(16), tick_of_ms(17), tick_of_ms(1000)), (0, 0, 1, 30));
        assert_eq!((ms_of_tick(0), ms_of_tick(1), ms_of_tick(2), ms_of_tick(30)), (0, 33, 66, 1000));
        assert_eq!((snap_ms(40), snap_ms(49), snap_ms(50), snap_ms(51)), (33, 33, 66, 66), "the nearer tick, halves going up");
        for tick in [0, 1, 2, 3, 29, 30, 31, 1000, 54_000, 108_001] {
            assert_eq!(tick_of_ms(ms_of_tick(tick)), tick, "tick {tick} round trips");
            assert_eq!(snap_ms(ms_of_tick(tick)), ms_of_tick(tick), "a time on the grid stays");
        }
    }
}
