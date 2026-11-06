//! The visual edges of one frozen screen, the sides smart selection's boxes
//! are made of. One pass down the frame compares each pixel with the one
//! before it on its row and the one above it. A step of 6 on some channel
//! between neighbours is an edge; so is a step of 6 across two pixels whose
//! halves are gentler, an edge drawn anti-aliased inside the middle pixel, as
//! at fractional scales. The two-pixel step counts only after a flat pixel,
//! so a gradient is no edge along its length. An edge needs one side flat
//! along it, within half a step: where both sides change, it is texture, as
//! in a photo. Edges join along their line into segments across gaps of up
//! to two pixels; a segment shorter than 12 DIP, or one its edges fill less
//! than three quarters of, is dropped, and past 200 000 segments the
//! shortest go.
//! Two lines a pixel apart are both kept: which of them is the outer one
//! depends on where the pointer is, so they are joined when boxes are read.
//! A line lies between two pixels: vertical line `x` between columns `x - 1`
//! and `x`, as a rectangle's exclusive right does. Positions are physical
//! pixels from the frame's top-left, held in 16 bits; the segments are kept
//! for lookups in `edge_lines`.

// -- Crate Imports --
use super::edge_lines::{EdgeLines, Segment};

/// The smallest step on some channel between neighbours that is an edge.
pub const EDGE_STEP: u8 = 6;

/// Half an edge step: a neighbour step below it is flat.
const HALF_STEP: u8 = EDGE_STEP / 2;

/// The longest gap, in pixels, a segment runs across.
pub const LONGEST_GAP: i32 = 2;

/// The shortest segment kept, in DIPs.
const SHORTEST_SEGMENT: u32 = 12;

/// The most segments one frame keeps.
const MOST_SEGMENTS: usize = 200_000;

/// How many steps the scan checks at once to pass over flat stretches.
const SKIP_CHUNK: usize = 32;

/// `dips` on a screen of `dpi`, in its pixels.
pub fn dips_to_pixels(dips: u32, dpi: u32) -> i32 {
    ((dips * dpi + 48) / 96) as i32
}

/// The vertical and horizontal edges of a frame of `width` by `height`
/// pixels, top-down BGRA rows, on a screen of `dpi`. A frame of 65 535
/// pixels or more either way, or whose bytes do not match its size, has none.
pub fn frame_edges(pixels: &[u8], width: usize, height: usize, dpi: u32) -> (EdgeLines, EdgeLines) {
    let limit = usize::from(u16::MAX);
    if width == 0 || height == 0 || width >= limit || height >= limit || pixels.len() != width * height * 4 {
        return (EdgeLines::default(), EdgeLines::default());
    }
    let shortest = dips_to_pixels(SHORTEST_SEGMENT, dpi).clamp(1, i32::from(u16::MAX)) as u16;
    let mut pass = Pass {
        width,
        shortest,
        across: vec![0; width],
        across_above: vec![0; width],
        down: vec![0; width],
        open: vec![OpenRun::NONE; width],
        vertical: Vec::new(),
        horizontal: Vec::new(),
    };
    (0..height).for_each(|row| pass.row(pixels, row));
    let (mut vertical, mut horizontal) = pass.finish();
    keep_longest(&mut vertical, &mut horizontal, MOST_SEGMENTS);
    (EdgeLines::new(vertical, width + 1, height), EdgeLines::new(horizontal, height + 1, width))
}

/// A segment still growing along its line: its first and last edge, how
/// many edges it holds and their steps' total.
#[derive(Clone, Copy)]
struct OpenRun {
    start: u16,
    last: u16,
    count: u16,
    total: u32,
}

impl OpenRun {
    const NONE: OpenRun = OpenRun { start: 0, last: 0, count: 0, total: 0 };
}

/// The pass's state between rows.
struct Pass {
    width: usize,
    shortest: u16,
    /// This row's steps across: `across[x]` between columns `x - 1` and `x`.
    across: Vec<u8>,
    across_above: Vec<u8>,
    /// The steps down into this row: `down[x]` from the row above at column `x`.
    down: Vec<u8>,
    /// The vertical segment growing on each line.
    open: Vec<OpenRun>,
    vertical: Vec<Segment>,
    horizontal: Vec<Segment>,
}

impl Pass {
    fn row(&mut self, pixels: &[u8], y: usize) {
        let stride = self.width * 4;
        let row = &pixels[y * stride..(y + 1) * stride];
        steps(&row[..stride - 4], &row[4..], &mut self.across[1..]);
        if y > 0 {
            steps(&pixels[(y - 1) * stride..y * stride], row, &mut self.down);
        }
        self.vertical_edges(row, y);
        if y > 0 {
            self.horizontal_edges(pixels, y);
        }
        std::mem::swap(&mut self.across, &mut self.across_above);
    }

    /// The edges between columns on row `y`, each grown into its line's run.
    fn vertical_edges(&mut self, row: &[u8], y: usize) {
        each_rise(&self.across, |x| {
            let step = self.across[x];
            let strength = match step {
                EDGE_STEP.. => step,
                _ if x >= 3 && self.across[x - 2] < HALF_STEP => pixel_step(row, (x - 2) * 4, x * 4),
                _ => return,
            };
            let noise = y > 0 && self.down[x - 1].min(self.down[x]) >= HALF_STEP;
            if strength >= EDGE_STEP && !noise {
                grow(&mut self.open[x], x as u16, y as u16, strength, self.shortest, &mut self.vertical);
            }
        });
    }

    /// The edges between rows `y - 1` and `y`, joined along that line.
    fn horizontal_edges(&mut self, pixels: &[u8], y: usize) {
        let stride = self.width * 4;
        let at = |row: usize, x: usize| row * stride + x * 4;
        let mut run = OpenRun::NONE;
        each_rise(&self.down, |x| {
            let step = self.down[x];
            let strength = match step {
                EDGE_STEP.. => step,
                _ if y >= 3 && pixel_step(pixels, at(y - 3, x), at(y - 2, x)) < HALF_STEP => {
                    pixel_step(pixels, at(y - 2, x), at(y, x))
                }
                _ => return,
            };
            let noise = self.across_above[x].min(self.across[x]) >= HALF_STEP;
            if strength >= EDGE_STEP && !noise {
                grow(&mut run, y as u16, x as u16, strength, self.shortest, &mut self.horizontal);
            }
        });
        close(run, y as u16, self.shortest, &mut self.horizontal);
    }

    /// Both directions' segments, the vertical runs still open closed.
    fn finish(mut self) -> (Vec<Segment>, Vec<Segment>) {
        for (line, run) in self.open.iter().enumerate() {
            close(*run, line as u16, self.shortest, &mut self.vertical);
        }
        (self.vertical, self.horizontal)
    }
}

/// The largest channel step between each pixel of `first` and the pixel at
/// its place in `second`, into `into`. A stretch where the two match byte
/// for byte, as most of a screen does, takes one comparison.
fn steps(first: &[u8], second: &[u8], into: &mut [u8]) {
    let stretches = first.chunks(SKIP_CHUNK * 4).zip(second.chunks(SKIP_CHUNK * 4)).zip(into.chunks_mut(SKIP_CHUNK));
    for ((first, second), into) in stretches {
        if first == second {
            into.fill(0);
            continue;
        }
        for ((one, other), step) in first.chunks_exact(4).zip(second.chunks_exact(4)).zip(into.iter_mut()) {
            let channel = |at: usize| one[at].abs_diff(other[at]);
            *step = channel(0).max(channel(1)).max(channel(2));
        }
    }
}

/// The largest channel step between the pixels at byte offsets `first` and
/// `second`.
fn pixel_step(pixels: &[u8], first: usize, second: usize) -> u8 {
    let channel = |at: usize| pixels[first + at].abs_diff(pixels[second + at]);
    channel(0).max(channel(1)).max(channel(2))
}

/// Calls `visit` with each place in `steps` of at least half an edge step,
/// passing over a flat chunk with one look.
fn each_rise(steps: &[u8], mut visit: impl FnMut(usize)) {
    for (chunk, part) in steps.chunks(SKIP_CHUNK).enumerate() {
        if part.iter().fold(0, |most, &step| most.max(step)) < HALF_STEP {
            continue;
        }
        for (offset, &step) in part.iter().enumerate() {
            if step >= HALF_STEP {
                visit(chunk * SKIP_CHUNK + offset);
            }
        }
    }
}

/// An edge at `at` along `line` added to `run`, which is closed into `found`
/// first when the gap before the edge is too long to run across.
fn grow(run: &mut OpenRun, line: u16, at: u16, strength: u8, shortest: u16, found: &mut Vec<Segment>) {
    if run.count > 0 && i32::from(at - run.last) <= LONGEST_GAP + 1 {
        (run.last, run.count, run.total) = (at, run.count + 1, run.total + u32::from(strength));
        return;
    }
    close(*run, line, shortest, found);
    *run = OpenRun { start: at, last: at, count: 1, total: u32::from(strength) };
}

/// `run` kept in `found` when it is at least `shortest` long and its edges
/// fill three quarters of it.
fn close(run: OpenRun, line: u16, shortest: u16, found: &mut Vec<Segment>) {
    let length = run.last + 1 - run.start;
    if run.count > 0 && length >= shortest && u32::from(run.count) * 4 >= u32::from(length) * 3 {
        let strength = (run.total / u32::from(run.count)) as u8;
        found.push(Segment { line, start: run.start, end: run.last + 1, strength });
    }
}

/// At most `most` segments of both directions kept, the shortest dropped.
fn keep_longest(vertical: &mut Vec<Segment>, horizontal: &mut Vec<Segment>, most: usize) {
    let total = vertical.len() + horizontal.len();
    if total <= most {
        return;
    }
    let mut lengths: Vec<u16> = vertical.iter().chain(horizontal.iter()).map(|segment| segment.length()).collect();
    let (_, &mut cut, _) = lengths.select_nth_unstable(total - most);
    // Every segment longer than the cut stays, and as many at the cut as
    // there is room for.
    let mut room = most - lengths.iter().filter(|&&length| length > cut).count();
    let mut keeps = |segment: &Segment| match segment.length() {
        length if length > cut => true,
        length if length == cut && room > 0 => {
            room -= 1;
            true
        }
        _ => false,
    };
    vertical.retain(&mut keeps);
    horizontal.retain(&mut keeps);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EdgeLines, Segment, frame_edges, keep_longest};

    /// BGRA bytes of a `width` by `height` frame, each pixel the grey
    /// `level` gives at its column and row.
    fn greys(width: usize, height: usize, level: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let pixel = |place: usize| {
            let grey = level(place % width, place / width);
            [grey, grey, grey, 255]
        };
        (0..width * height).flat_map(pixel).collect()
    }

    fn segment(line: u16, start: u16, end: u16, strength: u8) -> Segment {
        Segment { line, start, end, strength }
    }

    fn every(lines: &EdgeLines) -> Vec<Segment> {
        lines.on_lines(0, i32::MAX).to_vec()
    }

    #[test]
    fn a_step_of_eight_is_an_edge_and_a_step_of_five_is_not() {
        let card = |inside: u8| move |x: usize, y: usize| if (50..150).contains(&x) && (20..80).contains(&y) { inside } else { 200 };
        let (vertical, horizontal) = frame_edges(&greys(200, 100, card(208)), 200, 100, 96);
        assert_eq!(every(&vertical), [segment(50, 20, 80, 8), segment(150, 20, 80, 8)]);
        assert_eq!(every(&horizontal), [segment(20, 50, 150, 8), segment(80, 50, 150, 8)]);
        let (vertical, horizontal) = frame_edges(&greys(200, 100, card(205)), 200, 100, 96);
        assert_eq!((vertical.count(), horizontal.count()), (0, 0));
    }

    #[test]
    fn a_gradient_is_no_edge_along_its_length() {
        let soft = |x: usize, y: usize| (20 + x / 2 + y / 4) as u8;
        let (vertical, horizontal) = frame_edges(&greys(300, 200, soft), 300, 200, 96);
        assert_eq!((vertical.count(), horizontal.count()), (0, 0), "a step of one at most");
        // Four a column: each step past half an edge step, each two-pixel
        // step past a whole one, but never after a flat pixel.
        let ramp = |x: usize, _: usize| (30 + x * 4) as u8;
        let (vertical, horizontal) = frame_edges(&greys(50, 60, ramp), 50, 60, 96);
        assert_eq!((vertical.count(), horizontal.count()), (0, 0));
    }

    #[test]
    fn an_edge_drawn_inside_a_pixel_is_found_from_its_two_pixel_step() {
        // Column 40 is halfway between 100 and 110: two steps of five.
        let blended = |x: usize, _: usize| match x {
            0..40 => 100,
            40 => 105,
            _ => 110,
        };
        let (vertical, _) = frame_edges(&greys(100, 60, blended), 100, 60, 144);
        assert_eq!(every(&vertical), [segment(41, 0, 60, 10)]);
        let blended_down = |_: usize, y: usize| blended(y, 0);
        let (_, horizontal) = frame_edges(&greys(60, 100, blended_down), 60, 100, 144);
        assert_eq!(every(&horizontal), [segment(41, 0, 60, 10)]);
    }

    #[test]
    fn a_segment_runs_across_gaps_of_one_and_two_pixels_but_not_three() {
        let gaps = [20, 40, 41, 60, 61, 62];
        let stripe = |x: usize, y: usize| if x == 30 && !gaps.contains(&y) { 160 } else { 100 };
        let (vertical, _) = frame_edges(&greys(100, 100, stripe), 100, 100, 96);
        let both_sides = [segment(30, 0, 60, 60), segment(30, 63, 100, 60), segment(31, 0, 60, 60), segment(31, 63, 100, 60)];
        assert_eq!(every(&vertical), both_sides);
    }

    #[test]
    fn a_segment_shorter_than_twelve_dip_is_dropped_at_the_screen_s_own_scale() {
        // Thirteen rows: twelve DIPs at 100 percent, under them at 150.
        let stripe = |x: usize, y: usize| if x == 20 && (5..18).contains(&y) { 200 } else { 40 };
        let pixels = greys(60, 40, stripe);
        assert_eq!(frame_edges(&pixels, 60, 40, 96).0.count(), 2);
        assert_eq!(frame_edges(&pixels, 60, 40, 144).0.count(), 0);
    }

    #[test]
    fn past_the_cap_the_shortest_segments_go() {
        let mut vertical = vec![segment(1, 0, 5, 9), segment(2, 0, 20, 9), segment(3, 0, 12, 9)];
        let mut horizontal = vec![segment(4, 0, 12, 9), segment(5, 0, 30, 9)];
        keep_longest(&mut vertical, &mut horizontal, 3);
        assert_eq!((vertical, horizontal), (vec![segment(2, 0, 20, 9), segment(3, 0, 12, 9)], vec![segment(5, 0, 30, 9)]));
    }

    #[test]
    fn a_frame_whose_bytes_do_not_match_its_size_has_no_edges() {
        let (vertical, horizontal) = frame_edges(&[0; 12], 2, 2, 96);
        assert_eq!((vertical.count(), horizontal.count()), (0, 0));
    }
}
