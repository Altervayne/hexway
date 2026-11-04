//! The contrast card of the colour history window: the current colour as text
//! on the second, the ratio between them, and three marks - body text at 4.5,
//! large text at 3 and the stricter level at 7 - each with a glyph, never
//! colour alone. The ratio is the shipped `contrast_ratio`.

// -- Crate Imports --
use super::history_window::{Drawn, HistoryTarget, SIDE, Scene, rgb};
use crate::config::HexColour;
use crate::render::theme::{Rgb8, contrast_ratio};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_edit;
use crate::ui::glyphs::glyph_instruments::SWAP;
use crate::ui::settings_copy as copy;

/// The ratio body text needs, large text, and the stricter level.
pub const BODY_TEXT_RATIO: f32 = 4.5;
pub const LARGE_TEXT_RATIO: f32 = 3.0;
pub const STRICTER_RATIO: f32 = 7.0;

/// What a ratio passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marks {
    pub ratio: f32,
    pub body_text: bool,
    pub large_text: bool,
    pub stricter: bool,
}

impl Marks {
    /// The marks a `ratio` earns.
    pub fn of(ratio: f32) -> Marks {
        Marks {
            ratio,
            body_text: ratio >= BODY_TEXT_RATIO,
            large_text: ratio >= LARGE_TEXT_RATIO,
            stricter: ratio >= STRICTER_RATIO,
        }
    }

    /// The ratio to a tenth, cut and never rounded up, so the figure shown
    /// never claims a mark the ratio did not earn.
    pub fn shown(self) -> String {
        format!("{:.1}", (self.ratio * 10.0).floor() / 10.0)
    }
}

fn rgb8(colour: HexColour) -> Rgb8 {
    Rgb8::new(colour.red, colour.green, colour.blue)
}

/// The marks of `text` on `ground`.
pub fn marks_between(text: HexColour, ground: HexColour) -> Marks {
    Marks::of(contrast_ratio(rgb8(text), rgb8(ground)))
}

/// The colour `current` is set against: the one the person chose, else the
/// plain white or black it reads best on.
pub fn partner_of(current: HexColour, chosen: Option<HexColour>) -> HexColour {
    chosen.unwrap_or_else(|| {
        let white = HexColour { red: 255, green: 255, blue: 255 };
        let black = HexColour { red: 0, green: 0, blue: 0 };
        let on_white = contrast_ratio(rgb8(current), rgb8(white));
        if on_white >= contrast_ratio(rgb8(current), rgb8(black)) { white } else { black }
    })
}

// ########
// # Card #
// ########

/// Draw the card: the specimen in the two colours with Swap, and under it
/// the ratio and the three marks, wrapping onto a second line when they do
/// not fit. Before any pick it shows the control's own colours and "-".
pub(super) fn draw_contrast_card(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let current = scene.state.current;
    let ground = scene.partner().map_or(palette.surface_control, rgb);
    let ink = current.map_or(palette.text_disabled, rgb);
    let specimen = scene.specimen();
    context.fill_shape(&scene.shape(specimen), Fill::Solid(ground))?;
    context.outline_shape(&scene.shape(specimen), palette.stroke_subtle)?;
    let heading = LogicalRect { left: specimen.left + 12.0, right: specimen.left + 52.0, ..specimen };
    context.draw_text(scene.catalog.text(copy::HISTORY_SAMPLE), TextStyle::Heading, heading, ink, TextAlignment::Leading)?;
    let words = LogicalRect { left: specimen.left + 54.0, right: specimen.right - 48.0, ..specimen };
    context.draw_text(scene.catalog.text(copy::HISTORY_READABLE), TextStyle::Body, words, ink, TextAlignment::Leading)?;
    if let Some(colour) = current {
        draw_swap(context, scene, drawn)?;
        let partner = partner_of(colour, scene.state.second);
        draw_marks(context, scene, marks_between(colour, partner))?;
    } else {
        let top = scene.ratio_top();
        let dash = LogicalRect { left: SIDE, top, right: specimen.right, bottom: top + 28.0 };
        context.draw_text(scene.catalog.text(copy::HISTORY_NONE), TextStyle::BarValue, dash, palette.text_tertiary, TextAlignment::Leading)?;
    }
    Ok(())
}

/// Swap: the two colours trade places.
fn draw_swap(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let specimen = scene.specimen();
    let cell = LogicalRect { left: specimen.right - 40.0, top: specimen.top + 10.0, right: specimen.right - 12.0, bottom: specimen.top + 38.0 };
    let (hovered, pressed) = scene.is_hot(HistoryTarget::Swap);
    let fill = if pressed { palette.surface_pressed } else if hovered { palette.plate_hover } else { palette.surface_control };
    let radius = if scene.radius() > 0.0 { 6.0 } else { 0.0 };
    context.fill_shape(&Shape::RoundedRect { bounds: cell, radius }, Fill::Solid(fill))?;
    let glyph = LogicalRect { left: cell.left + 6.0, top: cell.top + 6.0, right: cell.right - 6.0, bottom: cell.bottom - 6.0 };
    context.stroke_glyph(&SWAP, glyph, palette.text_primary, scene.finish())?;
    if scene.focus_visible && scene.focus == Some(HistoryTarget::Swap) {
        crate::ui::controls::draw_focus_ring(context, palette, scene.style, cell, radius)?;
    }
    drawn.hits.push((cell, HistoryTarget::Swap));
    Ok(())
}

/// The ratio, then Body text, Large text and Stricter level, each with a tick
/// when passed and a cross when not, so colour is never the only sign.
fn draw_marks(context: &mut RenderContext<'_>, scene: &Scene<'_>, marks: Marks) -> Result<(), RenderError> {
    let palette = scene.palette;
    let ratio = scene.catalog.fill(copy::HISTORY_RATIO, [&scene.catalog.decimal_text(&marks.shown())]);
    let mut left = SIDE;
    let mut top = scene.ratio_top();
    let width = context.measure_text(&ratio, TextStyle::BarValue).width.ceil();
    let cell = LogicalRect { left, top, right: left + width, bottom: top + 18.0 };
    context.draw_text(&ratio, TextStyle::BarValue, cell, palette.text_primary, TextAlignment::Leading)?;
    left += width + 12.0;
    let verdicts = [
        (copy::HISTORY_BODY_TEXT, marks.body_text),
        (copy::HISTORY_LARGE_TEXT, marks.large_text),
        (copy::HISTORY_STRICTER, marks.stricter),
    ];
    for (name, passed) in verdicts {
        let text = scene.catalog.text(name);
        let text_width = context.measure_text(text, TextStyle::Caption).width.ceil();
        let whole = 16.0 + text_width;
        if left + whole > scene.specimen().right && left > SIDE {
            left = SIDE;
            top += 18.0;
        }
        let ink = if passed { palette.text_secondary } else { palette.status_critical };
        let glyph = if passed { &glyph_edit::CHECK } else { &glyph_edit::CLOSE };
        let mark = LogicalRect { left, top: top + 3.0, right: left + 12.0, bottom: top + 15.0 };
        context.stroke_glyph(glyph, mark, ink, scene.finish())?;
        let label = LogicalRect { left: left + 16.0, top, right: left + 16.0 + text_width + 2.0, bottom: top + 18.0 };
        context.draw_text(text, TextStyle::Caption, label, ink, TextAlignment::Leading)?;
        left += whole + 12.0;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Marks, marks_between, partner_of};
    use crate::config::HexColour;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    #[test]
    fn the_marks_turn_on_at_three_four_and_a_half_and_seven() {
        let marks = |ratio| {
            let marks = Marks::of(ratio);
            (marks.large_text, marks.body_text, marks.stricter)
        };
        assert_eq!(marks(2.99), (false, false, false));
        assert_eq!(marks(3.0), (true, false, false));
        assert_eq!(marks(4.49), (true, false, false));
        assert_eq!(marks(4.5), (true, true, false));
        assert_eq!(marks(6.99), (true, true, false));
        assert_eq!(marks(7.0), (true, true, true));
    }

    #[test]
    fn the_ratio_shown_is_cut_to_a_tenth_so_it_never_claims_a_pass_it_did_not_earn() {
        assert_eq!(Marks::of(4.49).shown(), "4.4");
        assert_eq!(Marks::of(4.5).shown(), "4.5");
        assert_eq!(Marks::of(21.0).shown(), "21.0");
    }

    #[test]
    fn white_on_black_passes_everything_and_blue_on_white_only_large_text() {
        let best = marks_between(colour("#FFFFFF"), colour("#000000"));
        assert!(best.ratio > 20.9 && best.stricter);
        let blue = marks_between(colour("#3D8BF2"), colour("#FFFFFF"));
        assert_eq!((blue.large_text, blue.body_text, blue.stricter), (true, false, false));
    }

    #[test]
    fn a_colour_with_no_partner_chosen_sets_against_the_plain_ground_it_reads_best_on() {
        assert_eq!(partner_of(colour("#15120E"), None), colour("#FFFFFF"));
        assert_eq!(partner_of(colour("#E8E6E2"), None), colour("#000000"));
        assert_eq!(partner_of(colour("#15120E"), Some(colour("#3D8BF2"))), colour("#3D8BF2"));
    }
}
