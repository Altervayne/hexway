//! The Hexway logo: four corner brackets of a flat-top hexagon and the
//! corridor bar through them, in the logo's own two oranges whatever the
//! theme. A caption shows the program's icon resource, whose small sides are
//! hand-hinted, at the hinted side nearest its box; the vector logo stands in
//! past the largest hinted side and when the device holds no such image, and
//! draws the window icon's fallback.
//! Where a list names a glyph, Hexway's own entries name the logo, a glyph
//! that carries its own colours, so every glyph call fills it whole in them.

// -- Crate Imports --
use crate::render::{
    Color, DpiScale, Error as RenderError, Glyph, GlyphPart, GlyphStep, LogicalPoint, LogicalRect, RenderContext,
    Shape, ShapeAxis,
};

use GlyphStep::{Close, Line, Move};

/// The logo's canvas, its source drawing's view box.
pub(super) const CANVAS: f32 = 500.0;

/// The brackets' and the bar's fills.
pub(super) const BRACKETS_COLOUR: Color = Color::from_rgb8(0xDD, 0x6B, 0x0D);
pub(super) const BAR_COLOUR: Color = Color::from_rgb8(0xAC, 0x5C, 0x1A);

/// The gap between the brackets at the top and bottom centre, across.
pub(super) const CENTRE_GAP: (f32, f32) = (222.261, 277.739);

/// The hexagon the brackets trace: its top and bottom, and how deep its
/// points run. The bar's tips are its points.
const OUTLINE_TOP: f32 = 35.31;
const OUTLINE_BOTTOM: f32 = 464.69;
const OUTLINE_POINT_DEPTH: f32 = 125.0;

/// The logo's box in a caption, a square.
const CAPTION_LOGO_SIDE: f32 = 20.0;

/// The sides, in pixels, the icon resource carries hand-hinted, ascending.
const HINTED_SIDES: [u32; 8] = [16, 20, 24, 30, 32, 36, 40, 48];

/// The tag that keeps the logo's image keys apart from every other image's.
const IMAGE_KEY_TAG: u64 = 0x4C4F_474F_0000_0000;

/// The logo's five figures: the corridor bar, its points running full width,
/// then the four brackets: bottom left, bottom right, top right, top left.
const FIGURES: &[GlyphStep] = &[
    Move(0.0, 250.0),
    Line(16.015, 222.494),
    Line(80.075, 222.494),
    Line(419.925, 222.494),
    Line(483.985, 222.494),
    Line(500.0, 250.0),
    Line(483.985, 277.506),
    Line(419.925, 277.506),
    Line(80.075, 277.506),
    Line(16.015, 277.506),
    Close,
    Move(125.0, 464.69),
    Line(32.03, 305.012),
    Line(96.09, 305.012),
    Line(157.03, 409.678),
    Line(222.261, 409.678),
    Line(222.261, 464.69),
    Close,
    Move(342.97, 409.678),
    Line(403.91, 305.012),
    Line(467.97, 305.012),
    Line(375.0, 464.69),
    Line(277.739, 464.69),
    Line(277.739, 409.678),
    Close,
    Move(277.739, 90.322),
    Line(277.739, 35.31),
    Line(375.0, 35.31),
    Line(467.97, 194.988),
    Line(403.91, 194.988),
    Line(342.97, 90.322),
    Close,
    Move(32.03, 194.988),
    Line(125.0, 35.31),
    Line(222.261, 35.31),
    Line(222.261, 90.322),
    Line(157.03, 90.322),
    Line(96.09, 194.988),
    Close,
];

/// The steps that draw the bar, the first figure.
const BAR_STEPS: usize = 11;

/// The whole logo in its own colours: whatever draws it, stroked or filled,
/// fills the bar and the brackets in them.
pub(in crate::ui) const LOGO: Glyph = Glyph {
    canvas: CANVAS,
    steps: FIGURES,
    parts: &[
        GlyphPart {
            steps: BAR.steps,
            color: BAR_COLOUR,
        },
        GlyphPart {
            steps: BRACKETS.steps,
            color: BRACKETS_COLOUR,
        },
    ],
};

/// The corridor bar, in the colour a call names.
pub(super) const BAR: Glyph = Glyph {
    canvas: CANVAS,
    steps: FIGURES.split_at(BAR_STEPS).0,
    parts: &[],
};

/// The four brackets, in the colour a call names.
pub(super) const BRACKETS: Glyph = Glyph {
    canvas: CANVAS,
    steps: FIGURES.split_at(BAR_STEPS).1,
    parts: &[],
};

/// The hinted side nearest a caption logo's box at `scale`, the smaller on a
/// tie, so the icon is drawn one pixel to one pixel and never resampled;
/// `None` past the largest, where a hinted image would shrink the logo and
/// the vector logo fills the box instead.
pub fn caption_logo_pixels(scale: DpiScale) -> Option<u32> {
    let wanted = scale.logical_to_physical(CAPTION_LOGO_SIDE).max(1) as u32;
    if HINTED_SIDES.into_iter().all(|side| wanted > side) {
        return None;
    }
    HINTED_SIDES.into_iter().min_by_key(|side| (side.abs_diff(wanted), *side))
}

/// The key the logo's image `pixels` square keeps on the device.
pub fn logo_image_key(pixels: u32) -> u64 {
    IMAGE_KEY_TAG | u64::from(pixels)
}

/// The logo from its vector data, filling the square `bounds`.
pub(in crate::ui) fn draw_logo(context: &mut RenderContext<'_>, bounds: LogicalRect) -> Result<(), RenderError> {
    // The logo keeps its own colours; an opaque ink keeps it opaque.
    context.fill_glyph(&LOGO, bounds, BRACKETS_COLOUR)
}

/// The hexagon the logo's brackets trace, for a logo filling the square
/// `bounds`: what a wash or a glow behind the logo follows.
pub(super) fn logo_outline(bounds: LogicalRect) -> Shape {
    let unit = bounds.width() / CANVAS;
    Shape::Hexagon {
        bounds: LogicalRect {
            top: bounds.top + OUTLINE_TOP * unit,
            bottom: bounds.top + OUTLINE_BOTTOM * unit,
            ..bounds
        },
        point_depth: OUTLINE_POINT_DEPTH * unit,
        axis: ShapeAxis::Horizontal,
    }
}

/// The logo in a caption, centred on `center`: the program's icon when the
/// device holds it at this scale's hinted side, else the vector logo.
pub(in crate::ui) fn draw_caption_logo(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
) -> Result<(), RenderError> {
    let half = CAPTION_LOGO_SIDE / 2.0;
    let bounds = LogicalRect {
        left: center.x - half,
        top: center.y - half,
        right: center.x + half,
        bottom: center.y + half,
    };
    if let Some(side) = caption_logo_pixels(context.dpi_scale())
        && context.draw_image(logo_image_key(side), bounds, 1.0)?
    {
        return Ok(());
    }
    draw_logo(context, bounds)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BAR, BRACKETS, CANVAS, CENTRE_GAP, HINTED_SIDES, LOGO, caption_logo_pixels, logo_image_key, logo_outline,
    };
    use crate::render::{DpiScale, Glyph, GlyphStep, LogicalRect, Shape};

    /// Each figure's points, in order.
    fn figures(glyph: &Glyph) -> Vec<Vec<(f32, f32)>> {
        let mut figures: Vec<Vec<(f32, f32)>> = Vec::new();
        for step in glyph.steps {
            match *step {
                GlyphStep::Move(x, y) => figures.push(vec![(x, y)]),
                GlyphStep::Line(x, y) => figures.last_mut().expect("a figure is open").push((x, y)),
                GlyphStep::Close => {}
                GlyphStep::Arc { .. } => panic!("the logo has no arc"),
            }
        }
        figures
    }

    #[test]
    fn the_vector_logo_is_the_source_drawing_s_points() {
        let bar: &[&[(f32, f32)]] = &[&[
            (0.0, 250.0),
            (16.015, 222.494),
            (80.075, 222.494),
            (419.925, 222.494),
            (483.985, 222.494),
            (500.0, 250.0),
            (483.985, 277.506),
            (419.925, 277.506),
            (80.075, 277.506),
            (16.015, 277.506),
        ]];
        let brackets: &[&[(f32, f32)]] = &[
            &[(125.0, 464.69), (32.03, 305.012), (96.09, 305.012), (157.03, 409.678), (222.261, 409.678), (222.261, 464.69)],
            &[(342.97, 409.678), (403.91, 305.012), (467.97, 305.012), (375.0, 464.69), (277.739, 464.69), (277.739, 409.678)],
            &[(277.739, 90.322), (277.739, 35.31), (375.0, 35.31), (467.97, 194.988), (403.91, 194.988), (342.97, 90.322)],
            &[(32.03, 194.988), (125.0, 35.31), (222.261, 35.31), (222.261, 90.322), (157.03, 90.322), (96.09, 194.988)],
        ];
        assert_eq!(BAR.canvas, 500.0);
        assert_eq!(BRACKETS.canvas, 500.0);
        assert_eq!(figures(&BAR), bar.iter().map(|figure| figure.to_vec()).collect::<Vec<_>>());
        assert_eq!(figures(&BRACKETS), brackets.iter().map(|figure| figure.to_vec()).collect::<Vec<_>>());
        for glyph in [BAR, BRACKETS] {
            let closes = glyph.steps.iter().filter(|step| **step == GlyphStep::Close).count();
            assert_eq!(closes, figures(&glyph).len(), "every figure is closed");
        }
        let whole = [figures(&BAR), figures(&BRACKETS)].concat();
        assert_eq!(figures(&LOGO), whole, "the logo is the bar and the brackets");
    }

    #[test]
    fn the_centre_gap_and_the_outline_are_the_brackets_own() {
        let points: Vec<(f32, f32)> = figures(&BRACKETS).into_iter().flatten().collect();
        let (gap_left, gap_right) = CENTRE_GAP;
        let inner_left = points.iter().filter(|(x, _)| *x < CANVAS / 2.0).map(|(x, _)| *x).fold(0.0, f32::max);
        let inner_right = points.iter().filter(|(x, _)| *x > CANVAS / 2.0).map(|(x, _)| *x).fold(CANVAS, f32::min);
        assert_eq!((inner_left, inner_right), (gap_left, gap_right));

        let bounds = LogicalRect { left: 0.0, top: 0.0, right: CANVAS, bottom: CANVAS };
        let outline = logo_outline(bounds);
        let Shape::Hexagon { bounds: hexagon, point_depth, .. } = outline else {
            panic!("a hexagon");
        };
        assert_eq!((hexagon.left, hexagon.right), (0.0, CANVAS), "the bar's tips are its points");
        let top = points.iter().map(|(_, y)| *y).fold(CANVAS, f32::min);
        let bottom = points.iter().map(|(_, y)| *y).fold(0.0, f32::max);
        assert_eq!((hexagon.top, hexagon.bottom), (top, bottom));
        // Each bracket's slanted outer edge runs along the outline's side.
        let slope = point_depth / (CANVAS / 2.0 - top);
        for (x, y) in [(32.03_f32, 194.988_f32), (32.03, 305.012), (467.97, 194.988), (467.97, 305.012)] {
            let from_tip = (y - CANVAS / 2.0).abs() * slope;
            assert!((x.min(CANVAS - x) - from_tip).abs() < 0.01, "({x}, {y}) is on the outline");
        }
    }

    #[test]
    fn only_the_logo_draws_as_the_logo_where_a_glyph_is_named() {
        assert_ne!(BAR, LOGO);
        assert_ne!(BRACKETS, LOGO);
        assert_ne!(crate::ui::glyphs::glyph_settings::WINDOW, LOGO);
    }

    #[test]
    fn the_brackets_mirror_across_both_axes() {
        let points: Vec<(f32, f32)> = figures(&BRACKETS).into_iter().flatten().collect();
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        for &(x, y) in &points {
            for mirrored in [(CANVAS - x, y), (x, CANVAS - y)] {
                assert!(points.iter().any(|point| near(*point, mirrored)), "({x}, {y}) has its mirror");
            }
        }
    }

    #[test]
    fn a_caption_takes_the_hinted_side_nearest_its_box_at_each_scale() {
        let side = |dpi: u32| caption_logo_pixels(DpiScale::from_dots_per_inch(dpi));
        assert_eq!(side(96), Some(20), "100 percent");
        assert_eq!(side(120), Some(24), "125 percent: 25 pixels");
        assert_eq!(side(144), Some(30), "150 percent");
        assert_eq!(side(168), Some(36), "175 percent: 35 pixels");
        assert_eq!(side(192), Some(40), "200 percent");
        assert_eq!(side(216), Some(48), "225 percent: 45 pixels");
        assert_eq!(side(48), Some(16), "below the smallest");
        assert_eq!(side(240), None, "250 percent: 50 pixels, past the largest, takes the vector logo");
        assert_eq!(side(264), None, "275 percent");
        assert_eq!(side(480), None, "far above the largest");
        for dpi in [96, 120, 144, 168, 192, 216] {
            assert!(side(dpi).is_some_and(|side| HINTED_SIDES.contains(&side)));
        }
        assert!(HINTED_SIDES.windows(2).all(|pair| pair[0] < pair[1]), "listed ascending, as the icon lists them");
    }

    #[test]
    fn each_side_keeps_its_own_key() {
        assert_ne!(logo_image_key(20), logo_image_key(24));
        assert_eq!(logo_image_key(20), logo_image_key(20));
    }
}
