//! What hangs from the line of the bar: a soft swell while it is shallow, a
//! card with corners once it is deep, one turning into the other as it grows.
//! On console its sides are straight cuts at thirty degrees.

// -- Crate Imports --
use crate::render::{Hanging, LogicalPoint};

/// The notch at rest: how wide, and how far down from the screen's top.
pub const NOTCH_REST_WIDTH: f32 = 132.0;
pub(super) const REST_HEIGHT: f32 = 39.0;

/// How far under the line it turns from a swell into a card, and over how
/// much.
const SWELLS_TO: f32 = 26.0;
const TURNS_OVER: f32 = 34.0;
/// Each side of the swell, and how much of it lies outside the width.
const RUN: f32 = 34.0;
const RUN_OUTSIDE: f32 = 16.0;
/// How far the swell's curve is pulled at its shallowest, how much more once
/// it is `SOFTEST` deep.
const PULLED: f32 = 0.5;
const PULLED_MORE: f32 = 0.42;
const SOFTEST: f32 = 44.0;
/// A card's corner at the line and at its foot, round and cut.
const HEAD: [f32; 2] = [14.0, 8.0];
const FOOT: [f32; 2] = [24.0, 18.0];
/// The straight part of a round corner's handles.
const HANDLE: f32 = 0.6;
/// The tangent of thirty degrees, the slope of a cut.
const SLOPE: f32 = 0.577;
/// Where a cut swell's side crosses its width.
const CUT_INSIDE: f32 = 6.0;

fn point(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x, y }
}

fn between(one: LogicalPoint, other: LogicalPoint, share: f32) -> LogicalPoint {
    point(one.x + (other.x - one.x) * share, one.y + (other.y - one.y) * share)
}

pub(super) fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The outline `width` by `height` about `middle`, hanging from a line at
/// `line`, `cut` for console.
pub(super) fn hanging(width: f32, height: f32, (line, middle): (f32, f32), cut: bool) -> Hanging {
    let (left, deep) = (middle - width / 2.0, (height - line).max(0.0));
    let card = smooth((deep - SWELLS_TO) / TURNS_OVER);
    let style = usize::from(cut);
    let (head, foot) = (HEAD[style].min(deep / 2.0), FOOT[style].min(deep / 2.0));
    let points = if cut { cut_side(left, (line, height), card, (head, foot)) } else { round_side(left, (line, height), card, (head, foot)) };
    Hanging { line, middle, left: points }
}

fn round_side(left: f32, (line, height): (f32, f32), card: f32, (head, foot): (f32, f32)) -> [LogicalPoint; 8] {
    let deep = height - line;
    let from = left - RUN_OUTSIDE;
    let pull = RUN * (PULLED + deep.min(SOFTEST) / SOFTEST * PULLED_MORE);
    let [start, first, second, end] = [point(from, line), point(from + pull, line), point(from + RUN - pull, height), point(from + RUN, height)];
    // The one curve of a swell as two that meet halfway.
    let halfway = |one, other| between(one, other, 0.5);
    let (near_start, handle, near_end) = (halfway(start, first), halfway(first, second), halfway(second, end));
    let (before, after) = (halfway(near_start, handle), halfway(handle, near_end));
    let middle = halfway(before, after);
    let swell = [start, near_start, before, middle, middle, after, near_end, end];
    let corners = [
        point(left - head, line),
        point(left - head + HANDLE * head, line),
        point(left, line + (1.0 - HANDLE) * head),
        point(left, line + head),
        point(left, height - foot),
        point(left, height - (1.0 - HANDLE) * foot),
        point(left + (1.0 - HANDLE) * foot, height),
        point(left + foot, height),
    ];
    std::array::from_fn(|index| between(swell[index], corners[index], card))
}

fn cut_side(left: f32, (line, height): (f32, f32), card: f32, (head, foot): (f32, f32)) -> [LogicalPoint; 8] {
    let deep = height - line;
    let (across, start, half) = (deep * SLOPE, left + CUT_INSIDE, line + deep / 2.0);
    let swell = [point(start - 0.4 * across, line), point(start + 0.1 * across, half), point(start + 0.1 * across, half), point(start + 0.6 * across, height)];
    let corners = [point(left - head, line), point(left, line + head), point(left, height - foot), point(left + SLOPE * foot, height)];
    let [first, second, third, fourth] = std::array::from_fn(|index| between(swell[index], corners[index], card));
    let thirds = |one, other| [one, between(one, other, 1.0 / 3.0), between(one, other, 2.0 / 3.0), other];
    let [[a, b, c, d], [e, f, g, h]] = [thirds(first, second), thirds(third, fourth)];
    [a, b, c, d, e, f, g, h]
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{NOTCH_REST_WIDTH, REST_HEIGHT, hanging};

    #[test]
    fn at_rest_it_stays_in_the_room_the_bar_keeps_free_and_falls_seven_under_the_band() {
        for cut in [false, true] {
            let rest = hanging(NOTCH_REST_WIDTH, REST_HEIGHT, (31.5, 500.0), cut);
            let (left, right) = rest.across(31.5).expect("at the line");
            assert!(left >= 500.0 - 84.0 && right <= 500.0 + 84.0, "{cut}: {left} {right}");
            assert_eq!(rest.left[7].y, 39.0);
        }
    }

    #[test]
    fn it_only_narrows_on_its_way_down_and_a_larger_one_holds_a_smaller() {
        for cut in [false, true] {
            let sizes = [(132.0, 39.0), (172.0, 50.0), (240.0, 69.0), (380.0, 95.0), (1080.0, 263.0), (1080.0, 721.0)];
            for pair in sizes.windows(2) {
                let [small, large] = [pair[0], pair[1]].map(|(width, height)| hanging(width, height, (31.5, 500.0), cut));
                assert!(large.left.windows(2).all(|two| two[0].x <= two[1].x + 0.01 && two[0].y <= two[1].y + 0.01), "{cut} {:?}", pair[1]);
                for step in 0..=20 {
                    let down = 31.5 + (pair[0].1 - 31.5) * step as f32 / 20.0;
                    let (one, other) = (small.across(down).expect("in it"), large.across(down).expect("in it"));
                    // Their feet at the line itself run out a different way.
                    assert!(other.0 <= one.0 + 1.0, "{cut} {:?} at {down}: {} over {}", pair[1], other.0, one.0);
                }
            }
        }
    }
}
