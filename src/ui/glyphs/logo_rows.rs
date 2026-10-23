//! The logo's hinted rows: for each pixel side from 16 to 84, the logo's
//! outline on whole pixels, the source drawing's proportions rounded so the
//! margin, stroke, arm, gap and half the bar still add up to half the side.
//! Each row is two glyphs, the bar and the brackets, on a canvas of its own
//! side's pixels, so any ink or clip draws it crisp. A box takes the row
//! nearest its pixels, the smaller on a tie, or a bitmap the largest row
//! within it, never under 16 pixels; well past the largest row the vector
//! logo fills it instead. The rows are the icon
//! file's own hinting: filled by exact pixel area, they rebuild its hinted
//! entries.

// -- Std Imports --
use std::sync::OnceLock;

// -- Crate Imports --
use super::logo::{BAR, BRACKETS, CANVAS, CENTRE_GAP, logo_outline};
use crate::render::{DpiScale, Glyph, GlyphStep, LogicalPoint, LogicalRect, Shape, ShapeAxis};

use BarEnds::{Point, Square, Step};

/// How a row's bar ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarEnds {
    /// Square, the full side across.
    Square,
    /// Square, its top and bottom rows a pixel short at each end.
    Step,
    /// Pointed, its tips on the hexagon the brackets trace.
    Point,
}

/// One row, in pixels: the margin over the brackets, their stroke, how far
/// their arms run on toward the bar, the gap to the bar, the bar's thickness,
/// where the hexagon's top corner sits across, and where each bracket ends at
/// the centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    side: u32,
    margin: u32,
    stroke: u32,
    arm: u32,
    gap: u32,
    bar: u32,
    corner: u32,
    end: u32,
    ends: BarEnds,
}

const fn row(side: u32, [margin, stroke, arm, gap, bar, corner, end]: [u32; 7], ends: BarEnds) -> Row {
    Row { side, margin, stroke, arm, gap, bar, corner, end, ends }
}

/// The rows, ascending: the icon file's hinted sides up to 48, then 60, 72
/// and 84, which only the drawing takes.
const ROWS: [Row; 13] = [
    row(16, [1, 2, 3, 1, 2, 4, 7], Square),
    row(20, [1, 2, 5, 1, 2, 5, 9], Square),
    row(24, [2, 3, 5, 1, 2, 6, 11], Square),
    row(28, [2, 3, 6, 1, 4, 7, 12], Step),
    row(30, [2, 4, 6, 1, 4, 7, 13], Step),
    row(32, [2, 4, 6, 2, 4, 8, 14], Step),
    row(36, [3, 4, 7, 2, 4, 9, 16], Step),
    row(40, [3, 4, 9, 2, 4, 10, 18], Step),
    row(42, [3, 5, 9, 2, 4, 10, 19], Step),
    row(48, [3, 5, 10, 3, 6, 12, 21], Point),
    row(60, [4, 7, 13, 3, 6, 15, 27], Point),
    row(72, [5, 8, 15, 4, 8, 18, 32], Point),
    row(84, [6, 9, 17, 5, 10, 21, 37], Point),
];

/// How many pixels past the largest row a box still takes it.
const PAST_LARGEST: u32 = 2;

/// A figure's corners, in pixels.
pub(super) type Figure = Vec<(f64, f64)>;

/// Each row's bar and brackets as glyph steps, in the rows' order, made once.
static ROW_STEPS: OnceLock<Vec<(Vec<GlyphStep>, Vec<GlyphStep>)>> = OnceLock::new();

/// How a box takes its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowFit {
    /// The row nearest the box's pixels, the smaller on a tie, which may
    /// overhang the box by a pixel or more on each side.
    Nearest,
    /// The largest row within the box's pixels, for a drawing that has
    /// nothing past its box, such as a bitmap.
    Within,
}

/// The logo laid out in a box: its bar and brackets as glyphs, the square
/// they fill and its side in device pixels, the brackets' centre gap across,
/// and the hexagon they trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LogoLayout {
    pub(super) bar: Glyph,
    pub(super) brackets: Glyph,
    pub(super) bounds: LogicalRect,
    pub(super) pixels: u32,
    pub(super) gap: (f32, f32),
    pub(super) outline: Shape,
}

/// The logo for a `side` DIP box centred on `center` at `scale`: the row
/// `fit` picks, on whole device pixels, or the vector logo on the box
/// snapped to them.
pub(super) fn logo_layout(center: LogicalPoint, side: f32, scale: DpiScale, fit: RowFit) -> LogoLayout {
    let Some(index) = row_index(side, scale, fit) else {
        return vector_layout(center, side, scale);
    };
    let row = &ROWS[index];
    let pixel = scale.device_pixel();
    let at = |pixels: u32| pixels as f32 * pixel;
    // The corner on the pixel nearest the centre less half the side.
    let left = (center.x / pixel - row.side as f32 / 2.0).round() * pixel;
    let top = (center.y / pixel - row.side as f32 / 2.0).round() * pixel;
    let bounds = LogicalRect { left, top, right: left + at(row.side), bottom: top + at(row.side) };
    let (bar, brackets) = row_glyphs(index);
    let hexagon = LogicalRect { top: top + at(row.margin), bottom: bounds.bottom - at(row.margin), ..bounds };
    LogoLayout {
        bar,
        brackets,
        bounds,
        pixels: row.side,
        gap: (left + at(row.end), bounds.right - at(row.end)),
        outline: Shape::Hexagon { bounds: hexagon, point_depth: at(row.corner), axis: ShapeAxis::Horizontal },
    }
}

/// The row a `side` DIP box takes at `scale` as `fit` says, by its place in
/// the rows; the smallest when none is within the box, so no logo is under 16
/// pixels; `None` more than two pixels past the largest.
fn row_index(side: f32, scale: DpiScale, fit: RowFit) -> Option<usize> {
    let wanted = scale.logical_to_physical(side).max(1) as u32;
    let largest = ROWS[ROWS.len() - 1].side;
    if wanted > largest + PAST_LARGEST {
        return None;
    }
    match fit {
        RowFit::Nearest => {
            (0..ROWS.len()).min_by_key(|index| (ROWS[*index].side.abs_diff(wanted), ROWS[*index].side))
        }
        RowFit::Within => Some((0..ROWS.len()).rev().find(|index| ROWS[*index].side <= wanted).unwrap_or(0)),
    }
}

/// The vector logo in a `side` DIP box centred on `center`, on whole device
/// pixels.
fn vector_layout(center: LogicalPoint, side: f32, scale: DpiScale) -> LogoLayout {
    let side = scale.snap(side);
    let left = scale.snap(center.x - side / 2.0);
    let top = scale.snap(center.y - side / 2.0);
    let bounds = LogicalRect { left, top, right: left + side, bottom: top + side };
    let unit = side / CANVAS;
    LogoLayout {
        bar: BAR,
        brackets: BRACKETS,
        bounds,
        pixels: scale.logical_to_physical(side).max(1) as u32,
        gap: (left + CENTRE_GAP.0 * unit, left + CENTRE_GAP.1 * unit),
        outline: logo_outline(bounds),
    }
}

/// The row at `index` as two glyphs on a canvas of its pixels: the bar,
/// then the brackets.
fn row_glyphs(index: usize) -> (Glyph, Glyph) {
    let rows = ROW_STEPS.get_or_init(|| {
        ROWS.iter()
            .map(|row| {
                let (bars, brackets) = figures(row);
                (steps(&bars), steps(&brackets))
            })
            .collect()
    });
    let (bar, brackets) = &rows[index];
    let canvas = ROWS[index].side as f32;
    (Glyph { canvas, steps: bar, parts: &[] }, Glyph { canvas, steps: brackets, parts: &[] })
}

/// `figures` as glyph steps, each figure closed.
fn steps(figures: &[Figure]) -> Vec<GlyphStep> {
    let mut steps = Vec::new();
    for figure in figures {
        for (index, &(x, y)) in figure.iter().enumerate() {
            let (x, y) = (x as f32, y as f32);
            steps.push(if index == 0 { GlyphStep::Move(x, y) } else { GlyphStep::Line(x, y) });
        }
        steps.push(GlyphStep::Close);
    }
    steps
}

/// The row's figures, in pixels: the bar's, then the four brackets, top left,
/// bottom left, top right, bottom right.
fn figures(row: &Row) -> (Vec<Figure>, Vec<Figure>) {
    let side = f64::from(row.side);
    let half = side / 2.0;
    let [margin, stroke, arm, gap, bar, corner, end] =
        [row.margin, row.stroke, row.arm, row.gap, row.bar, row.corner, row.end].map(f64::from);
    // The hexagon's slanted side, from its top corner to its point.
    let outer_x = |y: f64| corner * (half - y) / (half - margin);
    // The stroke's width along a row, across the slanted side.
    let across = stroke / (half - margin).atan2(corner).sin();
    let (first, second) = (margin + stroke, margin + stroke + arm);
    let top_left = [
        (outer_x(second), second),
        (corner, margin),
        (end, margin),
        (end, first),
        (outer_x(first) + across, first),
        (outer_x(second) + across, second),
    ];
    let brackets = [(false, false), (false, true), (true, false), (true, true)]
        .into_iter()
        .map(|(mirror_x, mirror_y)| {
            let mirrored = |value: f64, mirror: bool| if mirror { side - value } else { value };
            top_left.iter().map(|&(x, y)| (mirrored(x, mirror_x), mirrored(y, mirror_y))).collect()
        })
        .collect();
    let top = second + gap;
    let bottom = top + bar;
    let rectangle =
        |left: f64, top: f64, right: f64, bottom: f64| vec![(left, top), (right, top), (right, bottom), (left, bottom)];
    let bars = match row.ends {
        Square => vec![rectangle(0.0, top, side, bottom)],
        Step => vec![
            rectangle(1.0, top, side - 1.0, top + 1.0),
            rectangle(0.0, top + 1.0, side, bottom - 1.0),
            rectangle(1.0, bottom - 1.0, side - 1.0, bottom),
        ],
        Point => {
            let tip = outer_x(top);
            vec![vec![(0.0, half), (tip, top), (side - tip, top), (side, half), (side - tip, bottom), (tip, bottom)]]
        }
    };
    (bars, brackets)
}

/// Every row's side, ascending.
#[cfg(test)]
pub(super) fn row_sides() -> Vec<u32> {
    ROWS.iter().map(|row| row.side).collect()
}

/// The figures of the row `side` pixels across: the bar's, then the
/// brackets'.
#[cfg(test)]
pub(super) fn row_figures(side: u32) -> Option<(Vec<Figure>, Vec<Figure>)> {
    ROWS.iter().find(|row| row.side == side).map(figures)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarEnds, LogoLayout, ROWS, RowFit, figures, logo_layout, row_glyphs, row_index};
    use crate::render::{DpiScale, Glyph, GlyphStep, LogicalPoint, Shape};
    use crate::ui::glyphs::logo::{BAR, CANVAS, CENTRE_GAP};

    /// Each figure's points, in order.
    fn points(glyph: &Glyph) -> Vec<Vec<(f32, f32)>> {
        let mut figures: Vec<Vec<(f32, f32)>> = Vec::new();
        for step in glyph.steps {
            match *step {
                GlyphStep::Move(x, y) => figures.push(vec![(x, y)]),
                GlyphStep::Line(x, y) => figures.last_mut().expect("a figure is open").push((x, y)),
                GlyphStep::Close | GlyphStep::Arc { .. } => {}
            }
        }
        figures
    }

    fn whole(value: f32, pixel: f32) -> bool {
        ((value / pixel) - (value / pixel).round()).abs() < 1e-3
    }

    #[test]
    fn every_row_adds_up_to_its_side_with_an_even_bar_and_a_real_centre_gap() {
        assert!(ROWS.windows(2).all(|pair| pair[0].side < pair[1].side), "ascending");
        assert!(ROWS.iter().all(|row| row.side >= 16), "no row under 16 pixels");
        for row in ROWS {
            let sum = 2 * (row.margin + row.stroke + row.arm + row.gap) + row.bar;
            assert_eq!(sum, row.side, "row {}", row.side);
            assert_eq!(row.bar % 2, 0, "row {}: an even bar", row.side);
            assert!(row.side - 2 * row.end >= 2, "row {}: a centre gap of two pixels or more", row.side);
            assert!(row.corner < row.end, "row {}: the top runs on past the corner", row.side);
        }
        let ends: Vec<BarEnds> = ROWS.iter().map(|row| row.ends).collect();
        assert!(ends.windows(2).all(|pair| pair[0] as u8 <= pair[1] as u8), "square, then stepped, then pointed");
    }

    #[test]
    fn a_box_takes_the_nearest_row_the_smaller_on_a_tie_and_never_under_16() {
        let side = |box_side: f32, dpi: u32| {
            row_index(box_side, DpiScale::from_dots_per_inch(dpi), RowFit::Nearest).map(|index| ROWS[index].side)
        };
        let dpis = [96, 120, 144, 168, 192, 216, 240];
        let expected: [(f32, [Option<u32>; 7]); 5] = [
            (16.0, [16, 20, 24, 28, 32, 36, 40].map(Some)),
            (20.0, [20, 24, 30, 36, 40, 42, 48].map(Some)),
            (24.0, [24, 30, 36, 42, 48, 48, 60].map(Some)),
            (48.0, [Some(48), Some(60), Some(72), Some(84), None, None, None]),
            (14.0, [16, 16, 20, 24, 28, 32, 36].map(Some)),
        ];
        for (box_side, sides) in expected {
            for (dpi, wanted) in dpis.into_iter().zip(sides) {
                assert_eq!(side(box_side, dpi), wanted, "a {box_side} DIP box at {dpi}");
            }
        }
        assert_eq!(side(1.0, 96), Some(16), "the smallest row for the smallest box");
        assert_eq!((side(85.0, 96), side(86.0, 96), side(87.0, 96)), (Some(84), Some(84), None), "past the largest");
    }

    #[test]
    fn a_bitmap_takes_the_largest_row_within_it_and_never_under_16() {
        let side = |pixels: f32| {
            row_index(pixels, DpiScale::from_dots_per_inch(96), RowFit::Within).map(|index| ROWS[index].side)
        };
        // Windows' small and big icons from 100 to 250 percent.
        let icons = [(16.0, 16), (20.0, 20), (24.0, 24), (28.0, 28), (32.0, 32), (40.0, 40), (48.0, 48), (56.0, 48)];
        for (pixels, wanted) in icons.into_iter().chain([(64.0, 60), (72.0, 72), (80.0, 72), (35.0, 32)]) {
            assert_eq!(side(pixels), Some(wanted), "a {pixels} pixel bitmap");
        }
        assert_eq!(side(12.0), Some(16), "16 pixels at least");
        assert_eq!((side(86.0), side(87.0)), (Some(84), None), "past the largest, the vector fills the bitmap");
    }

    #[test]
    fn each_row_is_two_glyphs_on_its_own_pixels() {
        for (index, row) in ROWS.iter().enumerate() {
            let (bar, brackets) = row_glyphs(index);
            assert_eq!((bar.canvas, brackets.canvas), (row.side as f32, row.side as f32));
            assert!(bar.parts.is_empty() && brackets.parts.is_empty(), "drawn in any ink");
            let (bars, corners) = figures(row);
            let cast = |figures: Vec<Vec<(f64, f64)>>| -> Vec<Vec<(f32, f32)>> {
                figures.into_iter().map(|figure| figure.into_iter().map(|(x, y)| (x as f32, y as f32)).collect()).collect()
            };
            assert_eq!(points(&bar), cast(bars));
            assert_eq!(points(&brackets), cast(corners));
            assert_eq!(points(&brackets).len(), 4, "four brackets");
            for glyph in [bar, brackets] {
                let closes = glyph.steps.iter().filter(|step| **step == GlyphStep::Close).count();
                assert_eq!(closes, points(&glyph).len(), "every figure is closed");
                let on_canvas = |value: f32| (0.0..=glyph.canvas).contains(&value);
                let inside = points(&glyph).into_iter().flatten().all(|(x, y)| on_canvas(x) && on_canvas(y));
                assert!(inside, "row {} stays on its canvas", row.side);
            }
        }
    }

    #[test]
    fn the_brackets_mirror_across_both_axes_and_end_on_the_centre_gap() {
        for (index, row) in ROWS.iter().enumerate() {
            let (_, brackets) = row_glyphs(index);
            let corners: Vec<(f32, f32)> = points(&brackets).into_iter().flatten().collect();
            let side = row.side as f32;
            let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
            for &(x, y) in &corners {
                for mirrored in [(side - x, y), (x, side - y)] {
                    assert!(corners.iter().any(|point| near(*point, mirrored)), "row {}: ({x}, {y})", row.side);
                }
            }
            let inner_left = corners.iter().filter(|(x, _)| *x < side / 2.0).map(|(x, _)| *x).fold(0.0, f32::max);
            assert_eq!(inner_left, row.end as f32, "row {}", row.side);
            let top = corners.iter().map(|(_, y)| *y).fold(side, f32::min);
            assert_eq!(top, row.margin as f32, "row {}", row.side);
        }
    }

    #[test]
    fn a_hinted_box_sits_on_whole_pixels_with_the_row_s_gap_and_hexagon() {
        let center = LogicalPoint { x: 31.3, y: 23.7 };
        for (dpi, side) in [(96, 24), (120, 30), (144, 36), (168, 42), (192, 48)] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixel = scale.device_pixel();
            let LogoLayout { bounds, pixels, gap, outline, bar, .. } = logo_layout(center, 24.0, scale, RowFit::Nearest);
            assert_eq!((bar.canvas, pixels), (side as f32, side), "at {dpi}");
            for edge in [bounds.left, bounds.top, bounds.right, bounds.bottom, gap.0, gap.1] {
                assert!(whole(edge, pixel), "{edge} at {dpi}");
            }
            assert!(((bounds.width() / pixel) - side as f32).abs() < 1e-3, "the row's side at {dpi}");
            assert!((bounds.left + bounds.width() / 2.0 - center.x).abs() <= pixel / 2.0 + 1e-4, "centred at {dpi}");
            let row = ROWS.iter().find(|row| row.side == side).expect("a row");
            assert!(((gap.0 - bounds.left) / pixel - row.end as f32).abs() < 1e-3);
            assert!(((bounds.right - gap.1) / pixel - row.end as f32).abs() < 1e-3);
            let Shape::Hexagon { bounds: hexagon, point_depth, .. } = outline else {
                panic!("a hexagon");
            };
            assert_eq!((hexagon.left, hexagon.right), (bounds.left, bounds.right), "the bar's ends are its points");
            assert!(((hexagon.top - bounds.top) / pixel - row.margin as f32).abs() < 1e-3);
            assert!(((bounds.bottom - hexagon.bottom) / pixel - row.margin as f32).abs() < 1e-3);
            assert!((point_depth / pixel - row.corner as f32).abs() < 1e-3);
        }
    }

    #[test]
    fn past_the_largest_row_the_vector_logo_fills_the_snapped_box() {
        let scale = DpiScale::from_dots_per_inch(192);
        let center = LogicalPoint { x: 40.0, y: 40.0 };
        let layout = logo_layout(center, 48.0, scale, RowFit::Nearest);
        assert_eq!(layout, logo_layout(center, 48.0, scale, RowFit::Within), "either way");
        assert_eq!(layout.bar, BAR, "96 pixels takes the vector logo");
        assert_eq!((layout.bounds.left, layout.bounds.right, layout.pixels), (16.0, 64.0, 96));
        let unit = layout.bounds.width() / CANVAS;
        assert_eq!(layout.gap, (16.0 + CENTRE_GAP.0 * unit, 16.0 + CENTRE_GAP.1 * unit), "the source's own gap");
    }
}
