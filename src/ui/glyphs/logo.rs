//! The Hexway logo: four corner brackets of a flat-top hexagon and the
//! corridor bar through them, in the palette's logo inks (the brand's two
//! oranges on Corridor). It is drawn from its hinted row for the box's pixels, on whole
//! pixels at every scale, in a box never under 16 DIP; the vector drawing
//! here is the source the rows are rounded from, and fills a box past them.
//! Where a list names a glyph for Hexway itself (its Get started page), it
//! names the logo, a glyph that carries its own colours: the list's drawing
//! sends it to the hinted logo, and any other glyph call still fills it whole
//! in its colours. Hexway's settings show the nut instead.

// -- Crate Imports --
use super::logo_rows::{RowFit, logo_layout};
use crate::render::theme::LogoInks;
use crate::render::{
    Color, Error as RenderError, Glyph, GlyphFinish, GlyphPart, GlyphStep, LogicalPoint, LogicalRect, RenderContext,
    Shape, ShapeAxis,
};

use GlyphStep::{Close, Line, Move};

/// The logo's canvas, its source drawing's view box.
pub(super) const CANVAS: f32 = 500.0;

/// The brackets' and the bar's fills in the shipped brand files: what the
/// program's icon, the installer and the file icons carry. A logo drawn in
/// the app takes the palette's logo inks instead.
pub(super) const BRAND_BRACKETS: Color = Color::from_rgb8(0xDD, 0x6B, 0x0D);
pub(super) const BRAND_BAR: Color = Color::from_rgb8(0xAC, 0x5C, 0x1A);

/// The gap between the brackets at the top and bottom centre, across.
pub(super) const CENTRE_GAP: (f32, f32) = (222.261, 277.739);

/// The hexagon the brackets trace: its top and bottom, and how deep its
/// points run. The bar's tips are its points.
const OUTLINE_TOP: f32 = 35.31;
const OUTLINE_BOTTOM: f32 = 464.69;
const OUTLINE_POINT_DEPTH: f32 = 125.0;

/// The logo's box in a caption, a square.
const CAPTION_LOGO_SIDE: f32 = 20.0;

/// The smallest box the logo is drawn in: a smaller one grows about its
/// centre.
pub(super) const SMALLEST_BOX: f32 = 16.0;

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
            color: BRAND_BAR,
        },
        GlyphPart {
            steps: BRACKETS.steps,
            color: BRAND_BRACKETS,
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

/// The logo in `inks` at `opacity`, centred in the square `bounds`, grown to
/// 16 DIP when smaller: the hinted row nearest the box's pixels, or past the
/// rows the vector logo filling the box.
pub(in crate::ui) fn draw_logo(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    inks: &LogoInks,
    opacity: f32,
) -> Result<(), RenderError> {
    draw_logo_fitted(context, bounds, inks, opacity, RowFit::Nearest)
}

/// The logo as `draw_logo` draws it, its row picked as `fit` says.
pub(super) fn draw_logo_fitted(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    inks: &LogoInks,
    opacity: f32,
    fit: RowFit,
) -> Result<(), RenderError> {
    let center = LogicalPoint {
        x: (bounds.left + bounds.right) / 2.0,
        y: (bounds.top + bounds.bottom) / 2.0,
    };
    let layout = logo_layout(center, bounds.width().max(SMALLEST_BOX), context.dpi_scale(), fit);
    context.fill_glyph(&layout.brackets, layout.bounds, inks.brackets.with_alpha(opacity))?;
    context.fill_glyph(&layout.bar, layout.bounds, inks.bar.with_alpha(opacity))
}

/// Whether `glyph` in a box `side` DIP square is the logo with no room for
/// a plate under it: the logo is never drawn under 16 DIP.
pub(in crate::ui) fn logo_stands_alone(glyph: &Glyph, side: f32) -> bool {
    *glyph == LOGO && side < SMALLEST_BOX
}

/// A glyph a list names, in the square `bounds`: the logo drawn hinted in
/// `logo` at the ink's opacity, any other glyph stroked in `ink` with `finish`.
pub(in crate::ui) fn draw_listed_glyph(
    context: &mut RenderContext<'_>,
    glyph: &Glyph,
    bounds: LogicalRect,
    ink: Color,
    logo: &LogoInks,
    finish: GlyphFinish,
) -> Result<(), RenderError> {
    if *glyph == LOGO {
        return draw_logo(context, bounds, logo, ink.alpha);
    }
    context.stroke_glyph(glyph, bounds, ink, finish)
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

/// The logo in a caption, centred on `center`: the row for the caption's box,
/// made by the hinting rule the program's icon follows, so it draws within a
/// rasteriser's difference of the icon's entry of that side. The rows from 60
/// to 84 are the drawing's own: the icon holds none of them.
pub(in crate::ui) fn draw_caption_logo(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
    inks: &LogoInks,
) -> Result<(), RenderError> {
    let half = CAPTION_LOGO_SIDE / 2.0;
    let bounds = LogicalRect {
        left: center.x - half,
        top: center.y - half,
        right: center.x + half,
        bottom: center.y + half,
    };
    draw_logo(context, bounds, inks, 1.0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAR, BRACKETS, CANVAS, CENTRE_GAP, LOGO, logo_outline};
    use crate::render::{Glyph, GlyphStep, LogicalRect, Shape};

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
}
