//! The segments found in one direction on a frozen screen (`box_edges`),
//! kept for fast lookups: sorted by line, so the segments of a line and its
//! neighbours are one slice, and listed by the 32-pixel bands along their
//! lines they cross, so the segments crossing a row or a column are read
//! from one band. A segment spanning many bands is listed in each of them.

/// The positions along its lines one band covers.
const BAND: usize = 32;

/// A straight run of edge along one line, `start` to `end` exclusive, with
/// its mean step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub line: u16,
    pub start: u16,
    pub end: u16,
    pub strength: u8,
}

impl Segment {
    pub fn length(self) -> u16 {
        self.end - self.start
    }
}

/// One direction's segments, sorted by line then start, found by line or by
/// the position along their lines they cross.
#[derive(Debug, Default)]
pub struct EdgeLines {
    segments: Vec<Segment>,
    /// Where each line's segments begin, with one past the last line's end.
    line_starts: Vec<u32>,
    /// Where each band's members begin, with one past the last band's end.
    band_starts: Vec<u32>,
    /// The segments crossing each band, by their place in `segments`.
    band_members: Vec<u32>,
}

impl EdgeLines {
    /// `segments` on `lines` lines of `length` pixels each. Every segment's
    /// line is under `lines` and its end at most `length`.
    pub fn new(mut segments: Vec<Segment>, lines: usize, length: usize) -> EdgeLines {
        segments.sort_unstable_by_key(|segment| (segment.line, segment.start));
        let mut line_starts = vec![0_u32; lines + 1];
        for segment in &segments {
            line_starts[usize::from(segment.line) + 1] += 1;
        }
        accumulate(&mut line_starts);
        let bands = |segment: &Segment| usize::from(segment.start) / BAND..=(usize::from(segment.end) - 1) / BAND;
        let mut band_starts = vec![0_u32; length.div_ceil(BAND) + 1];
        for segment in &segments {
            bands(segment).for_each(|band| band_starts[band + 1] += 1);
        }
        accumulate(&mut band_starts);
        let mut next = band_starts.clone();
        let mut band_members = vec![0_u32; band_starts.last().map_or(0, |&total| total as usize)];
        for (place, segment) in segments.iter().enumerate() {
            for band in bands(segment) {
                band_members[next[band] as usize] = place as u32;
                next[band] += 1;
            }
        }
        EdgeLines { segments, line_starts, band_starts, band_members }
    }

    /// The segments on lines `from` to `to`, both included, by line.
    pub fn on_lines(&self, from: i32, to: i32) -> &[Segment] {
        let last = self.line_starts.len() as i32 - 2;
        let (from, to) = (from.max(0), to.min(last));
        if from > to {
            return &[];
        }
        &self.segments[self.line_starts[from as usize] as usize..self.line_starts[to as usize + 1] as usize]
    }

    /// The segments crossing position `at` along their lines.
    pub fn crossing(&self, at: i32) -> impl Iterator<Item = Segment> + '_ {
        let band = usize::try_from(at).map_or(usize::MAX, |at| at / BAND);
        let members = match (self.band_starts.get(band), band.checked_add(1).and_then(|next| self.band_starts.get(next))) {
            (Some(&start), Some(&end)) => &self.band_members[start as usize..end as usize],
            _ => &[],
        };
        let reaches = move |segment: &Segment| i32::from(segment.start) <= at && at < i32::from(segment.end);
        members.iter().map(|&place| self.segments[place as usize]).filter(reaches)
    }

    /// How many segments there are.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.segments.len()
    }

    /// The bytes held, for the index's footprint.
    #[cfg(test)]
    pub fn held_bytes(&self) -> usize {
        let words = self.line_starts.capacity() + self.band_starts.capacity() + self.band_members.capacity();
        self.segments.capacity() * size_of::<Segment>() + words * size_of::<u32>()
    }
}

/// Counts turned into running totals in place.
fn accumulate(counts: &mut [u32]) {
    let mut total = 0;
    for count in counts {
        total += *count;
        *count = total;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EdgeLines, Segment};

    fn segment(line: u16, start: u16, end: u16) -> Segment {
        Segment { line, start, end, strength: 9 }
    }

    #[test]
    fn segments_are_found_by_line_and_by_the_position_they_cross() {
        let found = vec![segment(5, 10, 100), segment(3, 0, 40), segment(5, 120, 140), segment(9, 30, 33)];
        let lines = EdgeLines::new(found, 12, 200);
        assert_eq!(lines.on_lines(4, 5), [segment(5, 10, 100), segment(5, 120, 140)], "by line, then start");
        let crossing = |at: i32| lines.crossing(at).map(|segment| segment.line).collect::<Vec<_>>();
        assert_eq!(crossing(32), [3, 5, 9]);
        assert_eq!(crossing(40), [5], "an end is past the segment");
        assert_eq!((crossing(130), crossing(-1), crossing(500)), (vec![5], vec![], vec![]));
        assert!(lines.on_lines(13, 20).is_empty() && EdgeLines::default().crossing(3).next().is_none());
        assert_eq!((lines.count(), segment(5, 10, 100).length()), (4, 90));
        assert!(lines.held_bytes() > 0);
    }
}
