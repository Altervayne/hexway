//! The hit partition along a bar: each element owns the band up to the middle
//! of the gap beside it, so the margins and the gaps between islands route to
//! the nearest element. A gap wider than a group gap gives each side a fixed
//! reach and the rest is a miss, so an empty stretch of bar never acts. The
//! first element runs to the band's start and the last to its end, so both
//! screen corners stay targets. Boundaries are computed once and shared, in
//! unrounded DIPs, so two neighbours never leave a pixel between them.

/// A gap this wide or narrower is split at its middle.
const SPLIT_GAP: f32 = 16.0;
/// How far an element reaches into a wider gap.
const WIDE_GAP_REACH: f32 = 8.0;

/// One element's drawn extent along the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    pub(super) start: f32,
    pub(super) end: f32,
}

/// The hit extent along the bar for each span, in order. `spans` are sorted
/// along the bar and do not overlap; `length` is the band's length.
pub(super) fn partition(spans: &[Span], length: f32) -> Vec<Span> {
    // For each gap between neighbours: where the left one's hit ends and the
    // right one's begins. The same value when the gap is split.
    let boundaries: Vec<(f32, f32)> = spans
        .windows(2)
        .map(|pair| {
            let (left, right) = (pair[0].end, pair[1].start);
            if right - left <= SPLIT_GAP {
                let middle = (left + right) / 2.0;
                (middle, middle)
            } else {
                (left + WIDE_GAP_REACH, right - WIDE_GAP_REACH)
            }
        })
        .collect();
    (0..spans.len())
        .map(|index| Span {
            start: if index == 0 {
                0.0
            } else {
                boundaries[index - 1].1
            },
            end: if index + 1 == spans.len() {
                length
            } else {
                boundaries[index].0
            },
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Span, partition};

    fn span(start: f32, end: f32) -> Span {
        Span { start, end }
    }

    #[test]
    fn narrow_gaps_split_at_their_middle_and_the_ends_reach_the_corners() {
        let hits = partition(
            &[span(8.0, 48.0), span(64.0, 144.0), span(152.0, 200.0)],
            208.0,
        );
        assert_eq!(
            hits,
            vec![span(0.0, 56.0), span(56.0, 148.0), span(148.0, 208.0)]
        );
    }

    #[test]
    fn a_wide_gap_gives_each_side_its_reach_and_leaves_the_rest_a_miss() {
        let hits = partition(&[span(8.0, 228.0), span(1676.0, 1912.0)], 1920.0);
        assert_eq!(hits, vec![span(0.0, 236.0), span(1668.0, 1920.0)]);
    }

    #[test]
    fn a_gap_of_a_group_gap_splits_and_a_wider_one_leaves_a_miss() {
        let split = partition(&[span(0.0, 40.0), span(56.0, 96.0)], 100.0);
        assert_eq!(split, vec![span(0.0, 48.0), span(48.0, 100.0)]);
        let reached = partition(&[span(0.0, 40.0), span(64.0, 104.0)], 110.0);
        assert_eq!(reached, vec![span(0.0, 48.0), span(56.0, 110.0)]);
    }

    #[test]
    fn hits_never_overlap_and_contain_their_spans() {
        let spans = [
            span(6.0, 62.0),
            span(70.0, 71.0),
            span(80.5, 300.25),
            span(900.0, 914.0),
        ];
        let hits = partition(&spans, 920.0);
        for (index, hit) in hits.iter().enumerate() {
            assert!(hit.start <= spans[index].start && hit.end >= spans[index].end);
            if index > 0 {
                assert!(hits[index - 1].end <= hit.start);
            }
        }
    }

    #[test]
    fn a_lone_element_owns_the_whole_band() {
        assert_eq!(partition(&[span(8.0, 48.0)], 500.0), vec![span(0.0, 500.0)]);
        assert!(partition(&[], 500.0).is_empty());
    }
}
