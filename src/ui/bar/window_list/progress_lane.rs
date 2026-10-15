//! What an app's progress draws in its lane, in whole device pixels from the
//! lane's start, apart from any drawing. Normal fills from the start to the
//! value, at least one pixel above none. Paused is dashes of 4 on and 2 off
//! from the start to the value, never fewer than two, so a copy paused at
//! none still reads as paused. An error is a full mark with a notch near its
//! end: a gap of 2 then a block of 4, whatever the value. Unknown length is
//! one segment, a quarter of the lane and never under 6, stepping through
//! four places once a second, or still in the lane's middle; every real fill
//! starts at the lane's start, so the still segment never reads as a value.
//! Lengths in DIPs are taken at the lane's scale and rounded to pixels.

// -- Crate Imports --
use crate::render::DpiScale;

/// How an app's progress stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneState {
    Normal,
    Paused,
    Error,
    /// Busy, with no known length.
    Unknown,
}

/// An app's progress as a lane shows it: the raw value, 0 to 65535.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressShown {
    pub state: LaneState,
    pub value: Option<u16>,
}

/// The colour role a piece of the lane takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum LaneRole {
    /// A fill or the unknown segment.
    Lit,
    Paused,
    Error,
}

/// One piece to fill: `size` pixels from `start` pixels along the lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct LanePart {
    pub(in crate::ui) start: u32,
    pub(in crate::ui) size: u32,
    pub(in crate::ui) role: LaneRole,
}

/// The most a progress value can be.
const FULL: u32 = 65535;

/// The pieces `progress` fills on a lane `length` pixels long at `scale`
/// device pixels per DIP; `step` is the second's place, 0 to 3, for an
/// unknown length that moves, and `still` keeps it in the middle.
pub(in crate::ui) fn lane_parts(progress: ProgressShown, length: u32, scale: f32, step: u8, still: bool) -> Vec<LanePart> {
    let pixels = |dips: f32| (dips * scale).round().max(1.0) as u32;
    let filled = fill_pixels(progress.value, length);
    match progress.state {
        LaneState::Normal if filled > 0 => vec![LanePart { start: 0, size: filled, role: LaneRole::Lit }],
        LaneState::Normal => Vec::new(),
        LaneState::Paused => {
            let (dash, gap) = (pixels(4.0), pixels(2.0));
            let reach = filled.max(dash * 2 + gap).min(length);
            (0..reach)
                .step_by((dash + gap) as usize)
                .map(|start| LanePart { start, size: dash.min(reach - start), role: LaneRole::Paused })
                .collect()
        }
        LaneState::Error => {
            let (block, gap) = (pixels(4.0).min(length), pixels(2.0));
            let mark = length.saturating_sub(block + gap);
            let mut parts = Vec::with_capacity(2);
            if mark > 0 {
                parts.push(LanePart { start: 0, size: mark, role: LaneRole::Error });
            }
            parts.push(LanePart { start: length - block, size: block, role: LaneRole::Error });
            parts
        }
        LaneState::Unknown => {
            let segment = pixels(6.0).max((length as f32 / 4.0).round() as u32).min(length);
            let room = length - segment;
            let start = if still { room / 2 } else { (f32::from(step.min(3)) * room as f32 / 3.0).round() as u32 };
            vec![LanePart { start, size: segment, role: LaneRole::Lit }]
        }
    }
}

/// Whether two progresses draw the same lane, `length` pixels long at
/// `scale`, at `step` or `still`.
pub(in crate::ui) fn lane_matches((fresh, old): (ProgressShown, ProgressShown), length: u32, scale: DpiScale, step: u8, still: bool) -> bool {
    let factor = 1.0 / scale.device_pixel();
    lane_parts(fresh, length, factor, step, still) == lane_parts(old, length, factor, step, still)
}

/// The pixels a value fills of `length`: rounded, and at least one above
/// none.
fn fill_pixels(value: Option<u16>, length: u32) -> u32 {
    match value.map(u32::from) {
        Some(value) if value > 0 => ((value * length + FULL / 2) / FULL).max(1),
        _ => 0,
    }
}

/// The value as the words say it, in whole percent: rounded, and 99 until
/// the progress is complete.
pub fn progress_percent(value: u16) -> u32 {
    let percent = (u32::from(value) * 100 + FULL / 2) / FULL;
    if u32::from(value) < FULL { percent.min(99) } else { 100 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LanePart, LaneRole, LaneState, ProgressShown, lane_matches, lane_parts, progress_percent};
    use crate::render::DpiScale;

    fn parts(state: LaneState, value: Option<u16>, length: u32) -> Vec<(u32, u32)> {
        spans(&lane_parts(ProgressShown { state, value }, length, 1.0, 0, false))
    }

    fn spans(parts: &[LanePart]) -> Vec<(u32, u32)> {
        parts.iter().map(|part| (part.start, part.start + part.size)).collect()
    }

    fn of(percent: u32) -> Option<u16> {
        Some((percent * 65535 / 100) as u16)
    }

    #[test]
    fn normal_fills_from_the_start_rounded_and_at_least_one_above_none() {
        assert_eq!(parts(LaneState::Normal, of(64), 28), [(0, 18)]);
        assert_eq!(parts(LaneState::Normal, Some(65535), 28), [(0, 28)]);
        assert_eq!(parts(LaneState::Normal, Some(1), 28), [(0, 1)], "one pixel above none");
        assert!(parts(LaneState::Normal, Some(0), 28).is_empty());
        assert!(parts(LaneState::Normal, None, 28).is_empty(), "no value reads as none");
        assert_eq!(parts(LaneState::Normal, Some(32768), 3), [(0, 2)], "rounded, not truncated");
        let roles = lane_parts(ProgressShown { state: LaneState::Normal, value: of(50) }, 28, 1.0, 0, false);
        assert!(roles.iter().all(|part| part.role == LaneRole::Lit));
    }

    #[test]
    fn paused_draws_dashes_to_the_value_never_fewer_than_two() {
        assert_eq!(parts(LaneState::Paused, Some(0), 28), [(0, 4), (6, 10)], "paused at none still shows");
        assert_eq!(parts(LaneState::Paused, None, 28), [(0, 4), (6, 10)]);
        assert_eq!(parts(LaneState::Paused, of(90), 28), [(0, 4), (6, 10), (12, 16), (18, 22), (24, 25)]);
        assert_eq!(parts(LaneState::Paused, Some(65535), 28), [(0, 4), (6, 10), (12, 16), (18, 22), (24, 28)]);
        assert_eq!(parts(LaneState::Paused, Some(0), 8), [(0, 4), (6, 8)], "a short lane keeps two");
        let doubled = lane_parts(ProgressShown { state: LaneState::Paused, value: Some(0) }, 56, 2.0, 0, false);
        assert_eq!(spans(&doubled), [(0, 8), (12, 20)], "4 on and 2 off in DIPs");
        assert!(doubled.iter().all(|part| part.role == LaneRole::Paused));
    }

    #[test]
    fn an_error_is_a_full_mark_notched_near_its_end_whatever_the_value() {
        for value in [None, Some(0), of(42), Some(65535)] {
            assert_eq!(parts(LaneState::Error, value, 28), [(0, 22), (24, 28)], "{value:?}");
        }
        let scaled = lane_parts(ProgressShown { state: LaneState::Error, value: None }, 42, 1.5, 0, false);
        assert_eq!(spans(&scaled), [(0, 33), (36, 42)]);
        assert!(scaled.iter().all(|part| part.role == LaneRole::Error));
        assert_eq!(parts(LaneState::Error, None, 5), [(1, 5)], "too short for the mark: the block alone");
    }

    #[test]
    fn unknown_length_steps_through_four_places_or_stands_in_the_middle() {
        let at = |step: u8, still: bool| spans(&lane_parts(ProgressShown { state: LaneState::Unknown, value: None }, 28, 1.0, step, still));
        assert_eq!([at(0, false), at(1, false), at(2, false), at(3, false)], [[(0, 7)], [(7, 14)], [(14, 21)], [(21, 28)]]);
        for step in 0..4 {
            assert_eq!(at(step, true), [(10, 17)], "still: centred");
        }
        assert_eq!(at(7, false), at(3, false), "a step past three stays at the end");
        let short = lane_parts(ProgressShown { state: LaneState::Unknown, value: None }, 12, 1.0, 1, false);
        assert_eq!(spans(&short), [(2, 8)], "never under 6");
        let wide = lane_parts(ProgressShown { state: LaneState::Unknown, value: None }, 120, 1.0, 0, true);
        assert_eq!(spans(&wide), [(45, 75)], "a quarter of a long lane");
    }

    #[test]
    fn at_a_fractional_scale_each_shape_rounds_its_dips_to_whole_pixels() {
        let at = |state: LaneState, length: u32, still: bool| {
            spans(&lane_parts(ProgressShown { state, value: Some(0) }, length, 1.25, 0, still))
        };
        assert_eq!(at(LaneState::Paused, 40, false), [(0, 5), (8, 13)], "5 on, 3 off");
        assert_eq!(at(LaneState::Error, 40, false), [(0, 32), (35, 40)]);
        assert_eq!(at(LaneState::Unknown, 16, true), [(4, 12)], "6 DIP is 8 pixels here, centred");
        assert_eq!(at(LaneState::Unknown, 16, false), [(0, 8)]);
    }

    #[test]
    fn two_values_match_when_they_draw_the_same_pixels_at_the_bar_s_scale() {
        let paused = |value: u16| ProgressShown { state: LaneState::Paused, value: Some(value) };
        let normal = |value: u16| ProgressShown { state: LaneState::Normal, value: Some(value) };
        let doubled = DpiScale::from_dots_per_inch(192);
        // 24576 fills 21 of 56 pixels and 25746 fills 22: one 8 pixel dash
        // covers both at twice the scale.
        assert!(lane_matches((paused(24576), paused(25746)), 56, doubled, 0, false));
        assert!(!lane_matches((normal(24576), normal(25746)), 56, doubled, 0, false), "a fill moved a pixel");
        assert!(!lane_matches((paused(24576), normal(24576)), 56, doubled, 0, false), "another shape");
        let error = |value: Option<u16>| ProgressShown { state: LaneState::Error, value };
        assert!(lane_matches((error(None), error(Some(9))), 28, DpiScale::from_dots_per_inch(96), 0, false));
    }

    #[test]
    fn every_piece_stays_inside_the_lane() {
        for state in [LaneState::Normal, LaneState::Paused, LaneState::Error, LaneState::Unknown] {
            for length in 1..=64 {
                for value in [None, Some(0), Some(1), Some(30_000), Some(65535)] {
                    for (step, still) in [(0, false), (2, false), (3, false), (0, true)] {
                        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                            for part in lane_parts(ProgressShown { state, value }, length, scale, step, still) {
                                assert!(part.size > 0 && part.start + part.size <= length, "{state:?} {length} {value:?} {scale}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_words_round_and_say_100_only_when_complete() {
        assert_eq!(progress_percent(19660), 30);
        assert_eq!(progress_percent(65534), 99);
        assert_eq!(progress_percent(65535), 100);
        assert_eq!(progress_percent(1), 0);
        assert_eq!(progress_percent(0), 0);
    }
}
