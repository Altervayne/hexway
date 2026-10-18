//! The Hexway logo: four corner brackets of a flat-top hexagon and the
//! corridor bar through them, in the logo's own two oranges whatever the
//! theme. A caption shows the program's icon resource, whose small sides are
//! hand-hinted, at the hinted side nearest its box; the vector logo stands in
//! when the device holds no such image, and draws the window icon's fallback.

// -- Crate Imports --
use crate::render::{Color, DpiScale, Error as RenderError, Glyph, GlyphStep, LogicalPoint, LogicalRect, RenderContext};

use GlyphStep::{Close, Line, Move};

/// The logo's canvas, its source drawing's view box.
const CANVAS: f32 = 500.0;

/// The brackets' and the bar's fills.
const BRACKETS_COLOUR: Color = Color::from_rgb8(0xDD, 0x6B, 0x0D);
const BAR_COLOUR: Color = Color::from_rgb8(0xAC, 0x5C, 0x1A);

/// The logo's box in a caption, a square.
const CAPTION_LOGO_SIDE: f32 = 20.0;

/// The sides, in pixels, the icon resource carries hand-hinted, ascending.
const HINTED_SIDES: [u32; 8] = [16, 20, 24, 30, 32, 36, 40, 48];

/// The tag that keeps the logo's image keys apart from every other image's.
const IMAGE_KEY_TAG: u64 = 0x4C4F_474F_0000_0000;

/// The corridor bar, its points running full width.
const BAR: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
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
    ],
};

/// The four brackets: bottom left, bottom right, top right, top left.
const BRACKETS: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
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
    ],
};

/// The hinted side nearest a caption logo's box at `scale`, the smaller on a
/// tie, so the icon is drawn one pixel to one pixel and never resampled.
pub fn caption_logo_pixels(scale: DpiScale) -> u32 {
    let wanted = scale.logical_to_physical(CAPTION_LOGO_SIDE).max(1) as u32;
    HINTED_SIDES
        .into_iter()
        .min_by_key(|side| (side.abs_diff(wanted), *side))
        .unwrap_or(wanted)
}

/// The key the logo's image `pixels` square keeps on the device.
pub fn logo_image_key(pixels: u32) -> u64 {
    IMAGE_KEY_TAG | u64::from(pixels)
}

/// The logo from its vector data, filling the square `bounds`.
pub(in crate::ui) fn draw_logo(context: &mut RenderContext<'_>, bounds: LogicalRect) -> Result<(), RenderError> {
    context.fill_glyph(&BAR, bounds, BAR_COLOUR)?;
    context.fill_glyph(&BRACKETS, bounds, BRACKETS_COLOUR)
}

/// The logo in a caption, centred on `center`: the program's icon when the
/// device holds it at this scale's side, else the vector logo.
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
    let key = logo_image_key(caption_logo_pixels(context.dpi_scale()));
    if context.draw_image(key, bounds, 1.0)? {
        return Ok(());
    }
    draw_logo(context, bounds)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BAR, BRACKETS, CANVAS, HINTED_SIDES, caption_logo_pixels, logo_image_key};
    use crate::render::{DpiScale, Glyph, GlyphStep};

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
        assert_eq!(side(96), 20, "100 percent");
        assert_eq!(side(120), 24, "125 percent: 25 pixels");
        assert_eq!(side(144), 30, "150 percent");
        assert_eq!(side(168), 36, "175 percent: 35 pixels");
        assert_eq!(side(192), 40, "200 percent");
        assert_eq!(side(216), 48, "225 percent: 45 pixels");
        assert_eq!(side(48), 16, "below the smallest");
        assert_eq!(side(480), 48, "above the largest");
        for dpi in [96, 120, 144, 168, 192, 216] {
            assert!(HINTED_SIDES.contains(&side(dpi)));
        }
    }

    #[test]
    fn each_side_keeps_its_own_key() {
        assert_ne!(logo_image_key(20), logo_image_key(24));
        assert_eq!(logo_image_key(20), logo_image_key(20));
    }
}
