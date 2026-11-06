//! Visual boxes under the pointer: the rectangles drawn on a frozen screen,
//! read from its edges (`box_edges`). For a point, the candidate sides are
//! the twelve nearest lines crossing its row on each side and its column
//! above and below. Lines a pixel apart are one side, set on the outer of
//! them, so a box takes its one-pixel border in. A choice of four sides is a
//! box when each side's line reaches both of its corners and covers 90
//! percent of its span between them, a corner allowed to round off over up
//! to 8 DIP (a quarter of the span at most), and it is at least 16 DIP each
//! way. The screen's own edges count as
//! lines, so a panel against them is a box, but the whole screen is not one.
//! Boxes rank by the cover of their weakest side, then the step of their
//! weakest side, then a plausible aspect, then the smaller; the best are
//! taken while each nests strictly with all taken so far, up to six, and come
//! innermost first. Two boxes whose four sides lie within 3 DIP are one.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use super::super::session::frame_set::{Frame, VirtualPoint, VirtualRect};
use super::box_edges::{EDGE_STEP, LONGEST_GAP, dips_to_pixels, frame_edges};
use super::edge_lines::{EdgeLines, Segment};

/// The candidate sides taken on each side of the point.
const NEAREST: usize = 12;

/// How far, in DIPs, a rounded corner keeps a side off its span's end.
const CORNER: u32 = 8;

/// The smallest box each way, in DIPs.
const SMALLEST_BOX: u32 = 16;

/// How close, in DIPs, two boxes' sides lie when they are one box.
const SAME_BOX: u32 = 3;

/// The least percent of its span a side covers.
const LEAST_COVER: u8 = 90;

/// The most boxes under one point.
const MOST_BOXES: usize = 6;

/// The longest side against the shortest, past which a box is an unlikely one.
const PLAUSIBLE_ASPECT: i32 = 20;

/// The best boxes ranked first; the rest are ranked only when these run out.
const FIRST_LOOK: usize = 64;

/// The smallest box the hover lights, in DIPs. A smaller box is still a
/// level to step to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeFloor {
    pub width: u32,
    pub height: u32,
}

impl Default for SizeFloor {
    fn default() -> SizeFloor {
        SizeFloor { width: 32, height: 20 }
    }
}

/// One screen's edges, ready for the boxes under any point on it.
#[derive(Debug)]
pub struct BoxIndex {
    origin: VirtualPoint,
    width: i32,
    height: i32,
    dpi: u32,
    /// Edges between columns, along rows.
    vertical: EdgeLines,
    /// Edges between rows, along columns.
    horizontal: EdgeLines,
}

/// A candidate side: its line, the step of its line where the point's row
/// or column crosses it, and the stretches along it its lines cover.
struct Side {
    line: i32,
    strength: u8,
    cover: Vec<(i32, i32)>,
}

impl BoxIndex {
    /// The edges of `frame`, read in one pass.
    pub fn new<Pixels: AsRef<[u8]>>(frame: &Frame<Pixels>) -> BoxIndex {
        let bounds = frame.bounds();
        let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let (vertical, horizontal) = frame_edges(frame.pixels().as_ref(), width as usize, height as usize, frame.dpi());
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        BoxIndex { origin, width, height, dpi: frame.dpi(), vertical, horizontal }
    }

    /// The boxes holding `point`, innermost first, each strictly inside the
    /// next; none off the screen.
    pub fn boxes_at(&self, point: VirtualPoint) -> Vec<VirtualRect> {
        let (x, y) = (point.x - self.origin.x, point.y - self.origin.y);
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Vec::new();
        }
        let (lefts, rights) = sides(&self.vertical, x, y, (self.width, self.height));
        let (tops, bottoms) = sides(&self.horizontal, y, x, (self.height, self.width));
        let (areas, keys) = self.ranked_boxes([&lefts, &rights, &tops, &bottoms]);
        let shift = |area: VirtualRect| VirtualRect {
            left: area.left + self.origin.x,
            top: area.top + self.origin.y,
            right: area.right + self.origin.x,
            bottom: area.bottom + self.origin.y,
        };
        ladder(&areas, keys, self.dips(SAME_BOX)).into_iter().map(shift).collect()
    }

    /// The innermost box of `ladder` at least `floor` each way: the one the
    /// hover lights.
    pub fn lit_box(&self, ladder: &[VirtualRect], floor: SizeFloor) -> Option<VirtualRect> {
        let (width, height) = (self.dips(floor.width), self.dips(floor.height));
        ladder.iter().copied().find(|area| area.right - area.left >= width && area.bottom - area.top >= height)
    }

    /// The bytes the index holds.
    pub fn held_bytes(&self) -> usize {
        size_of::<BoxIndex>() + self.vertical.held_bytes() + self.horizontal.held_bytes()
    }

    fn dips(&self, dips: u32) -> i32 {
        dips_to_pixels(dips, self.dpi)
    }

    /// Every choice of sides that is a box, in the frame's own pixels, with
    /// its rank key: lower ranks first.
    fn ranked_boxes(&self, [lefts, rights, tops, bottoms]: [&[Side]; 4]) -> (Vec<VirtualRect>, Vec<u64>) {
        let (smallest, corner) = (self.dips(SMALLEST_BOX), self.dips(CORNER));
        let (left_cover, right_cover) = (covers(lefts, tops, bottoms, corner), covers(rights, tops, bottoms, corner));
        let (top_cover, bottom_cover) = (covers(tops, lefts, rights, corner), covers(bottoms, lefts, rights, corner));
        let across = |side: usize, one: usize, other: usize| (side * tops.len() + one) * bottoms.len() + other;
        let down = |side: usize, one: usize, other: usize| (side * lefts.len() + one) * rights.len() + other;
        let (mut areas, mut keys) = (Vec::new(), Vec::new());
        for (left_place, left) in lefts.iter().enumerate() {
            for (right_place, right) in rights.iter().enumerate().filter(|(_, right)| right.line - left.line >= smallest) {
                for (top_place, top) in tops.iter().enumerate() {
                    for (bottom_place, bottom) in bottoms.iter().enumerate() {
                        let area = VirtualRect { left: left.line, top: top.line, right: right.line, bottom: bottom.line };
                        let whole = area == VirtualRect { left: 0, top: 0, right: self.width, bottom: self.height };
                        if area.bottom - area.top < smallest || whole {
                            continue;
                        }
                        let cover = left_cover[across(left_place, top_place, bottom_place)]
                            .min(right_cover[across(right_place, top_place, bottom_place)])
                            .min(top_cover[down(top_place, left_place, right_place)])
                            .min(bottom_cover[down(bottom_place, left_place, right_place)]);
                        if cover >= LEAST_COVER {
                            let strength = left.strength.min(right.strength).min(top.strength).min(bottom.strength);
                            keys.push(rank_key(area, cover, strength, areas.len()));
                            areas.push(area);
                        }
                    }
                }
            }
        }
        (areas, keys)
    }
}

/// The candidate sides before and after `across` among the lines crossing
/// `along`, nearest first, the screen's edges at 0 and `end` among them.
/// `length` is how long every line is.
fn sides(lines: &EdgeLines, across: i32, along: i32, (end, length): (i32, i32)) -> (Vec<Side>, Vec<Side>) {
    let (mut before, mut after) = (vec![(0, EDGE_STEP)], vec![(end, EDGE_STEP)]);
    for segment in lines.crossing(along) {
        let line = i32::from(segment.line);
        let side = if line <= across { &mut before } else { &mut after };
        side.push((line, segment.strength));
    }
    before.sort_unstable_by_key(|&(line, _)| Reverse(line));
    after.sort_unstable_by_key(|&(line, _)| line);
    let screen_edge = |line: i32| line == 0 || line == end;
    (grouped(lines, &before, screen_edge, length), grouped(lines, &after, screen_edge, length))
}

/// The nearest sides, lines a pixel apart joined into one side set on the
/// outer line. A side on a screen edge covers its whole length.
fn grouped(lines: &EdgeLines, nearest_first: &[(i32, u8)], screen_edge: impl Fn(i32) -> bool, length: i32) -> Vec<Side> {
    let mut groups: Vec<(i32, i32, u8)> = Vec::with_capacity(NEAREST);
    for &(line, strength) in nearest_first {
        let full = groups.len() == NEAREST;
        match groups.last_mut() {
            Some((_, outer, most)) if (line - *outer).abs() <= 1 => (*outer, *most) = (line, (*most).max(strength)),
            _ if full => break,
            _ => groups.push((line, line, strength)),
        }
    }
    let side = |(inner, outer, strength): (i32, i32, u8)| {
        let cover = match screen_edge(outer) {
            true => vec![(0, length)],
            false => merged(lines.on_lines(inner.min(outer) - 1, inner.max(outer) + 1)),
        };
        Side { line: outer, strength, cover }
    };
    groups.into_iter().map(side).collect()
}

/// The stretches `segments` cover along their lines, overlapping ones and
/// ones a short gap apart joined.
fn merged(segments: &[Segment]) -> Vec<(i32, i32)> {
    let mut stretches: Vec<(i32, i32)> = segments.iter().map(|segment| (i32::from(segment.start), i32::from(segment.end))).collect();
    stretches.sort_unstable();
    let mut joined: Vec<(i32, i32)> = Vec::with_capacity(stretches.len());
    for (start, end) in stretches {
        match joined.last_mut() {
            Some((_, last_end)) if start <= *last_end + LONGEST_GAP => *last_end = (*last_end).max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

/// Each of `sides`' cover over every span from one of `first` to one of
/// `second`, read once rather than once a box: side by side, then by `first`,
/// then by `second`.
fn covers(sides: &[Side], first: &[Side], second: &[Side], corner: i32) -> Vec<u8> {
    let mut found = Vec::with_capacity(sides.len() * first.len() * second.len());
    for side in sides {
        for one in first {
            found.extend(second.iter().map(|other| cover_percent(&side.cover, one.line, other.line, corner)));
        }
    }
    found
}

/// The percent of the span `from` to `to` that `cover` covers, `corner`
/// pixels (a quarter of the span at most) left off at each end. A cover that
/// misses either end is none: the line stops short of a corner, so the side
/// belongs to a smaller box.
fn cover_percent(cover: &[(i32, i32)], from: i32, to: i32, corner: i32) -> u8 {
    let trim = corner.min((to - from) / 4);
    let (low, high) = (from + trim, to - trim);
    let reaches = |at: i32| cover.iter().any(|&(start, end)| start <= at && at < end);
    if high <= low || !reaches(low) || !reaches(high - 1) {
        return 0;
    }
    let covered: i32 = cover.iter().map(|&(start, end)| (end.min(high) - start.max(low)).max(0)).sum();
    (i64::from(covered) * 100 / i64::from(high - low)) as u8
}

/// A box's rank as one number, lower first: the weakest cover, the weakest
/// step, a plausible aspect, the smaller area, then `place` among the boxes
/// in the low bits.
fn rank_key(area: VirtualRect, cover: u8, strength: u8, place: usize) -> u64 {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let unlikely = width.max(height) > PLAUSIBLE_ASPECT * width.min(height);
    let size = (i64::from(width) * i64::from(height)).min((1 << 30) - 1) as u64;
    let ranks = (u64::from(100 - cover.min(100)) << 56) | (u64::from(u8::MAX - strength) << 48) | (u64::from(unlikely) << 47);
    ranks | (size << 17) | place as u64
}

/// The best boxes that nest strictly, at most six, innermost first. `same`
/// is how close two boxes' sides lie when they are one.
fn ladder(areas: &[VirtualRect], mut keys: Vec<u64>, same: i32) -> Vec<VirtualRect> {
    let split = keys.len().min(FIRST_LOOK);
    if split < keys.len() {
        keys.select_nth_unstable(split);
    }
    let (first, rest) = keys.split_at_mut(split);
    let mut taken: Vec<VirtualRect> = Vec::with_capacity(MOST_BOXES);
    'ranked: for part in [first, rest] {
        part.sort_unstable();
        for key in part.iter() {
            if taken.len() == MOST_BOXES {
                break 'ranked;
            }
            let area = areas[(key & ((1 << 17) - 1)) as usize];
            if taken.iter().all(|kept| (holds(*kept, area) || holds(area, *kept)) && !alike(*kept, area, same)) {
                taken.push(area);
            }
        }
    }
    taken.sort_by_key(|area| i64::from(area.right - area.left) * i64::from(area.bottom - area.top));
    taken
}

/// Whether `inner` lies inside `outer` and is not it.
fn holds(outer: VirtualRect, inner: VirtualRect) -> bool {
    let inside = outer.left <= inner.left && outer.top <= inner.top && inner.right <= outer.right && inner.bottom <= outer.bottom;
    inside && outer != inner
}

/// Whether every side of `one` lies within `same` of the same side of `other`.
fn alike(one: VirtualRect, other: VirtualRect, same: i32) -> bool {
    let near = |first: i32, second: i32| (first - second).abs() <= same;
    near(one.left, other.left) && near(one.top, other.top) && near(one.right, other.right) && near(one.bottom, other.bottom)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{BoxIndex, SizeFloor, holds};
    use crate::screen_tools::session::frame_set::{Frame, Pixel, VirtualRect};
    use crate::screen_tools::test_support::{painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// A frame at `origin` and `dpi`, each pixel the grey `level` gives at
    /// its column and row in the frame.
    fn greys(origin: (i32, i32), (width, height): (u32, u32), dpi: u32, level: impl Fn(i32, i32) -> u8) -> Frame<Vec<u8>> {
        let mut bytes = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let grey = level(x, y);
                bytes.extend_from_slice(&[grey, grey, grey, 255]);
            }
        }
        Frame::new(point(origin.0, origin.1), width, height, dpi, bytes).expect("a whole frame")
    }

    /// Grey rectangles over a grey background, the last on top.
    fn panels(origin: (i32, i32), size: (u32, u32), dpi: u32, background: u8, shapes: &[(VirtualRect, u8)]) -> Frame<Vec<u8>> {
        let grey = |level: u8| Pixel { red: level, green: level, blue: level };
        let shapes: Vec<(VirtualRect, Pixel)> = shapes.iter().map(|&(shape, level)| (shape, grey(level))).collect();
        painted(origin, size, dpi, grey(background), &shapes)
    }

    #[test]
    fn nested_panels_make_a_ladder_innermost_first_wherever_the_screen_sits() {
        let (outer, middle, inner) = (area(1020, 220, 1380, 480), area(1060, 260, 1340, 440), area(1120, 300, 1260, 400));
        let index = BoxIndex::new(&panels((1000, 200), (400, 300), 96, 40, &[(outer, 70), (middle, 100), (inner, 130)]));
        assert_eq!(index.boxes_at(point(1150, 350)), [inner, middle, outer]);
        assert_eq!(index.boxes_at(point(1070, 270)), [middle, outer], "between the middle and inner panels");
    }

    #[test]
    fn a_one_pixel_stroke_eight_from_its_background_is_a_box_with_the_stroke_inside() {
        let card = area(50, 40, 250, 160);
        let index = BoxIndex::new(&panels((0, 0), (300, 200), 96, 200, &[(card, 208), (area(51, 41, 249, 159), 200)]));
        assert_eq!(index.boxes_at(point(150, 100)), [card]);
    }

    #[test]
    fn a_soft_gradient_holds_no_box() {
        let index = BoxIndex::new(&greys((0, 0), (300, 200), 96, |x, y| (20 + x / 2 + y / 4) as u8));
        for at in [point(150, 100), point(20, 20), point(280, 180)] {
            assert!(index.boxes_at(at).is_empty(), "{at:?}");
        }
    }

    #[test]
    fn a_panel_with_anti_aliased_sides_at_150_percent_is_a_box_within_a_pixel() {
        // The panel runs from 60.5 to 240.5 across and 40.5 to 160.5 down,
        // so its first and last columns and rows are half covered.
        let cover = |at: i32, from: i32, to: i32| match at {
            _ if at == from || at == to => 1,
            _ if at > from && at < to => 2,
            _ => 0,
        };
        // A difference of 10 steps 5 each side of the half pixel, under an
        // edge step; one of 40 steps 20.
        for difference in [10, 40] {
            let level = |x, y| (100 + difference * cover(x, 60, 240) * cover(y, 40, 160) / 4) as u8;
            let boxes = BoxIndex::new(&greys((0, 0), (300, 200), 144, level)).boxes_at(point(150, 100));
            assert_eq!(boxes.len(), 1, "{difference}: {boxes:?}");
            let found = boxes[0];
            let close = |line: i32, edge: i32| (edge..=edge + 1).contains(&line);
            let sides = close(found.left, 60) && close(found.right, 240) && close(found.top, 40) && close(found.bottom, 160);
            assert!(sides, "{difference}: {found:?}");
        }
    }

    #[test]
    fn a_panel_with_corners_rounded_over_eight_dip_is_a_box() {
        let (left, top, right, bottom) = (40, 30, 260, 170);
        for dpi in [96, 144] {
            let radius = 8 * dpi as i32 / 96;
            // A pixel is inside when its centre lies within the radius of
            // the rectangle inset by the radius; in half pixels.
            let inside = |x: i32, y: i32| {
                let (centre_x, centre_y) = (2 * x + 1, 2 * y + 1);
                let off_x = centre_x - centre_x.clamp(2 * (left + radius), 2 * (right - radius));
                let off_y = centre_y - centre_y.clamp(2 * (top + radius), 2 * (bottom - radius));
                off_x * off_x + off_y * off_y <= 4 * radius * radius
            };
            let index = BoxIndex::new(&greys((0, 0), (300, 200), dpi, |x, y| if inside(x, y) { 90 } else { 60 }));
            assert_eq!(index.boxes_at(point(150, 100)), [area(left, top, right, bottom)], "at {dpi} dpi");
        }
    }

    #[test]
    fn a_text_block_makes_no_box_of_its_glyphs() {
        // Four lines of thirty glyphs ten pixels tall, nine apart so the bars
        // of neighbouring E and T join: H, a closed O, E and T.
        let glyphs: [&[(i32, i32, i32, i32)]; 4] = [
            &[(0, 0, 2, 10), (5, 0, 7, 10), (0, 4, 7, 6)],
            &[(0, 0, 7, 10), (2, 2, 5, 8)],
            &[(0, 0, 2, 10), (0, 0, 7, 2), (0, 4, 6, 6), (0, 8, 7, 10)],
            &[(0, 0, 8, 2), (3, 0, 5, 10)],
        ];
        let text = |paper: u8| -> Vec<(VirtualRect, u8)> {
            let mut shapes = Vec::new();
            for (line, place) in (0..4).flat_map(|line| (0..30).map(move |place| (line, place))) {
                let (x, y) = (20 + place * 9, 30 + line * 20);
                for (stroke, &(left, top, right, bottom)) in glyphs[place as usize % 4].iter().enumerate() {
                    // The O's second stroke is its paper-coloured hole.
                    let ink = if place % 4 == 1 && stroke == 1 { paper } else { 30 };
                    shapes.push((area(x + left, y + top, x + right, y + bottom), ink));
                }
            }
            shapes
        };
        let inside_text = [point(21, 31), point(25, 35), point(100, 55), point(200, 75), point(150, 95)];
        let bare = BoxIndex::new(&panels((0, 0), (400, 200), 96, 225, &text(225)));
        assert!(inside_text.iter().all(|at| bare.boxes_at(*at).is_empty()));
        let panel = area(10, 10, 390, 190);
        let mut on_panel = vec![(panel, 245)];
        on_panel.extend(text(245));
        let index = BoxIndex::new(&panels((0, 0), (400, 200), 96, 225, &on_panel));
        assert!(inside_text.iter().all(|at| index.boxes_at(*at) == [panel]), "only the panel");
    }

    #[test]
    fn photo_like_noise_holds_no_box() {
        // Each pixel near the mean of its left and upper neighbours, then
        // jittered: blotches and grain.
        let (width, height) = (400_usize, 300_usize);
        let mut seed = 7_u32;
        let mut jitter = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            i32::from((seed >> 24) as u8) / 6 - 21
        };
        let mut levels = vec![128_i32; width * height];
        for place in 0..width * height {
            let left = if place % width > 0 { levels[place - 1] } else { 128 };
            let up = if place >= width { levels[place - width] } else { 128 };
            levels[place] = ((left + up) / 2 + jitter()).clamp(30, 230);
        }
        let frame = greys((0, 0), (width as u32, height as u32), 96, |x, y| levels[y as usize * width + x as usize] as u8);
        let index = BoxIndex::new(&frame);
        for at in [point(200, 150), point(30, 30), point(370, 270), point(100, 200), point(320, 60)] {
            assert!(index.boxes_at(at).is_empty(), "{at:?}: {:?}", index.boxes_at(at));
        }
    }

    #[test]
    fn a_border_broken_by_one_and_two_pixel_gaps_is_still_a_box() {
        let stroke = |x: i32, y: i32| {
            let upright = (x == 50 || x == 249) && (40..160).contains(&y);
            let level = (y == 40 || y == 159) && (50..250).contains(&x);
            let along = if upright { y } else { x };
            (upright || level) && along % 10 != 5 && !(100..102).contains(&along)
        };
        let index = BoxIndex::new(&greys((0, 0), (300, 200), 96, |x, y| if stroke(x, y) { 120 } else { 220 }));
        assert_eq!(index.boxes_at(point(150, 100)), [area(50, 40, 250, 160)]);
    }

    #[test]
    fn a_pointer_outside_every_box_or_off_the_screen_finds_none() {
        let card = area(100, 50, 200, 150);
        let index = BoxIndex::new(&panels((0, 0), (300, 200), 96, 40, &[(card, 160)]));
        assert_eq!(index.boxes_at(point(150, 100)), [card]);
        for at in [point(20, 100), point(150, 20), point(20, 20), point(-5, 10), point(300, 10), point(10, 200)] {
            assert!(index.boxes_at(at).is_empty(), "{at:?}");
        }
    }

    #[test]
    fn the_dip_limits_scale_with_each_screen_s_dpi() {
        // Twenty pixels are 20 DIP at 100 percent but 13 at 150, under the
        // 16 a box needs; twenty-six are 17 there.
        let screen = |origin_x: i32, dpi: u32| {
            let small = area(origin_x + 20, 20, origin_x + 40, 40);
            let large = area(origin_x + 80, 20, origin_x + 106, 46);
            (BoxIndex::new(&panels((origin_x, 0), (200, 100), dpi, 40, &[(small, 200), (large, 200)])), small, large)
        };
        let (plain, small, large) = screen(0, 96);
        assert_eq!((plain.boxes_at(point(30, 30)), plain.boxes_at(point(90, 30))), (vec![small], vec![large]));
        let (scaled, _, large) = screen(200, 144);
        assert!(scaled.boxes_at(point(230, 30)).is_empty(), "13 DIP across");
        assert_eq!(scaled.boxes_at(point(290, 30)), [large]);
    }

    #[test]
    fn the_ladder_nests_strictly_and_stops_at_six_boxes() {
        // Eight concentric panels, each 25 lighter than the one round it.
        let rings: Vec<(VirtualRect, u8)> = (0..8)
            .map(|ring| (area(15 + 20 * ring, 15 + 20 * ring, 385 - 20 * ring, 385 - 20 * ring), (45 + 25 * ring) as u8))
            .collect();
        let ladder = BoxIndex::new(&panels((0, 0), (400, 400), 96, 20, &rings)).boxes_at(point(200, 200));
        let innermost: Vec<VirtualRect> = rings.iter().rev().take(6).map(|&(ring, _)| ring).collect();
        assert_eq!(ladder, innermost);
        assert!(ladder.windows(2).all(|pair| holds(pair[1], pair[0])), "each strictly inside the next");
    }

    #[test]
    fn the_hover_lights_the_innermost_box_at_least_the_size_floor() {
        let index = BoxIndex::new(&panels((0, 0), (100, 100), 144, 40, &[]));
        // At 150 percent, 32 x 20 DIP is 48 x 30 pixels.
        let (narrow, short, wide) = (area(0, 0, 47, 60), area(0, 0, 60, 29), area(0, 0, 48, 30));
        assert_eq!(index.lit_box(&[narrow, short, wide], SizeFloor::default()), Some(wide));
        assert_eq!(index.lit_box(&[narrow, wide], SizeFloor { width: 16, height: 16 }), Some(narrow));
        assert_eq!(index.lit_box(&[narrow, short], SizeFloor::default()), None);
    }

    // ===================
    //  Timing.
    // ===================

    /// A rectangle of a desk in units of a 1920 x 1080 screen, filled.
    fn fill(bytes: &mut [u8], (width, unit): (usize, usize), (left, top, right, bottom): (usize, usize, usize, usize), grey: u8) {
        for row in top * unit..bottom * unit {
            let line = &mut bytes[(row * width + left * unit) * 4..(row * width + right * unit) * 4];
            line.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&[grey, grey.saturating_sub(4), grey, 255]));
        }
    }

    /// A busy desk: three windows, each with a title bar, a side list, and
    /// a grid of bordered cards full of text; one holds a photo.
    fn desk(width: usize, height: usize) -> Vec<u8> {
        let (mut bytes, scale) = ([40, 36, 40, 255].repeat(width * height), (width, width / 1920));
        for (x, y, across, down) in [(50, 50, 1000, 700), (900, 150, 950, 850), (150, 750, 700, 300)] {
            fill(&mut bytes, scale, (x, y, x + across, y + down), 90);
            fill(&mut bytes, scale, (x + 1, y + 1, x + across - 1, y + down - 1), 243);
            fill(&mut bytes, scale, (x + 1, y + 32, x + 180, y + down - 1), 249);
            for row in 0..(down - 60) / 28 {
                let top = y + 40 + row * 28;
                fill(&mut bytes, scale, (x + 12, top, x + 28, top + 16), 120);
                (0..12).for_each(|glyph| fill(&mut bytes, scale, (x + 36 + glyph * 7, top + 3, x + 37 + glyph * 7, top + 12), 40));
            }
            for (column, row) in (0..(across - 220) / 250).flat_map(|column| (0..(down - 80) / 200).map(move |row| (column, row))) {
                let (left, top) = (x + 200 + column * 250, y + 60 + row * 200);
                fill(&mut bytes, scale, (left, top, left + 230, top + 180), 220);
                fill(&mut bytes, scale, (left + 1, top + 1, left + 229, top + 179), 255);
                for (line, glyph) in (0..5).flat_map(|line| (0..28).map(move |glyph| (line, glyph))) {
                    let (gx, gy) = (left + 12 + glyph * 7, top + 20 + line * 16);
                    fill(&mut bytes, scale, (gx, gy, gx + 1, gy + 9), 30);
                    fill(&mut bytes, scale, (gx, gy + 4 * (glyph % 3), gx + 5, gy + 4 * (glyph % 3) + 1), 30);
                }
            }
        }
        let mut seed = 11_u32;
        let (photo_x, photo_y) = (1000 * scale.1, 700 * scale.1);
        for row in photo_y..photo_y + 250 * scale.1 {
            for pixel in bytes[(row * width + photo_x) * 4..(row * width + photo_x + 400 * scale.1) * 4].chunks_exact_mut(4) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                pixel[..3].copy_from_slice(&[(seed >> 24) as u8, (seed >> 16) as u8 / 2 + 60, 140]);
            }
        }
        bytes
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "timed in a release build: cargo test --release box_")]
    fn box_index_builds_in_25_ms_and_answers_in_half_a_millisecond_at_4k() {
        for (width, height, dpi) in [(3840_usize, 2160_usize, 144), (1920, 1080, 96)] {
            let frame = Frame::new(point(0, 0), width as u32, height as u32, dpi, desk(width, height)).expect("a whole frame");
            // The best of five builds, so one busy moment counts against none.
            let mut index = BoxIndex::new(&frame);
            let mut build = Duration::MAX;
            for _ in 0..5 {
                let started = Instant::now();
                index = BoxIndex::new(&frame);
                build = build.min(started.elapsed());
            }
            let (mut slowest, mut total, mut boxes) = (Duration::ZERO, Duration::ZERO, 0);
            let points: Vec<_> = (0..18 * 32).map(|place| point((place % 32 * width / 32 + 7) as i32, (place / 32 * height / 18 + 5) as i32)).collect();
            for at in &points {
                let mut best = Duration::MAX;
                for _ in 0..3 {
                    let started = Instant::now();
                    let found = index.boxes_at(*at);
                    best = best.min(started.elapsed());
                    boxes += found.len();
                }
                (slowest, total) = (slowest.max(best), total + best);
            }
            let segments = index.vertical.count() + index.horizontal.count();
            let mean = total / points.len() as u32;
            println!(
                "{width}x{height} at {dpi} dpi: build {build:?}, query mean {mean:?} slowest {slowest:?}, {segments} segments, {} KB, {} boxes",
                index.held_bytes() / 1024,
                boxes / 3
            );
            assert!(build < Duration::from_millis(25), "{width}x{height}: the build took {build:?}");
            assert!(slowest < Duration::from_micros(500), "{width}x{height}: the slowest query took {slowest:?}");
        }
        // A 4K screen of pure grain, where no stretch is flat: the ceiling,
        // printed only.
        let mut seed = 3_u32;
        let grain: Vec<u8> = (0..3840 * 2160 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let frame = Frame::new(point(0, 0), 3840, 2160, 144, grain).expect("a whole frame");
        let started = Instant::now();
        let index = BoxIndex::new(&frame);
        println!("3840x2160 of grain: build {:?}, {} segments", started.elapsed(), index.vertical.count() + index.horizontal.count());
    }
}
