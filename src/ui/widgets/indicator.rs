//! One of Hexway's own indicators, closing the tray group: the microphone,
//! the camera or the location in use, or the input language's letters. Each
//! is its own cell in the primary text colour with no plate at rest and no
//! orange: its presence is the signal. A click opens the matching page of
//! Windows' settings. A Wide bar gives each a row with its words.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{Orientation, WidgetFrame};
use crate::ui::controls::centred_box;
use crate::ui::copy::indicator_short;
use crate::ui::glyphs::shell_glyphs::{CAMERA, CONSOLE_MICROPHONE, LOCATION, LOCATION_DOT, MICROPHONE};
use crate::ui::status::{IndicatorKind, IndicatorsShown};
use crate::ui::widget::{Widget, WidgetAction};

/// The glyph's side, and where a Wide row's glyph and words sit from the
/// element's start.
const GLYPH: f32 = 16.0;
const WIDE_GLYPH_LEFT: f32 = 12.0;
const WIDE_WORDS: (f32, f32) = (40.0, 8.0);
/// Under this cross a language shows two letters.
const THREE_LETTER_CROSS: f32 = 28.0;

pub(in crate::ui) struct Indicator {
    kind: IndicatorKind,
    shown: Rc<RefCell<IndicatorsShown>>,
}

impl Indicator {
    pub(in crate::ui) fn new(kind: IndicatorKind, shown: Rc<RefCell<IndicatorsShown>>) -> Indicator {
        Indicator { kind, shown }
    }
}

/// The letters a language cell shows across `cross`.
pub(in crate::ui) fn language_letters(letters: &str, cross: f32) -> String {
    let most = if cross < THREE_LETTER_CROSS { 2 } else { 3 };
    letters.chars().take(most).collect()
}

/// A Wide row's glyph box in an element of `bounds`, and the room for its
/// words.
pub(in crate::ui) fn indicator_wide_row(bounds: LogicalRect) -> (LogicalRect, LogicalRect) {
    let top = bounds.top + (bounds.height() - GLYPH) / 2.0;
    let left = bounds.left + WIDE_GLYPH_LEFT;
    let glyph = LogicalRect { left, top, right: left + GLYPH, bottom: top + GLYPH };
    let room = LogicalRect {
        left: bounds.left + WIDE_WORDS.0,
        right: bounds.right - WIDE_WORDS.1,
        ..bounds
    };
    (glyph, room)
}

impl Widget for Indicator {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let look = frame.look;
        let palette = look.palette;
        let shown = self.shown.borrow();
        let bounds = frame.bounds;
        let wide = look.spec.is_wide().then(|| indicator_wide_row(bounds));
        let glyph_box = wide.map_or_else(|| centred_box(bounds, GLYPH), |(glyph, _)| glyph);
        let finish = if look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let ink = palette.text_primary;
        match self.kind {
            IndicatorKind::Microphone if look.spec.is_console() => context.stroke_glyph(&CONSOLE_MICROPHONE, glyph_box, ink, finish)?,
            IndicatorKind::Microphone => context.stroke_glyph(&MICROPHONE, glyph_box, ink, finish)?,
            IndicatorKind::Camera => context.stroke_glyph(&CAMERA, glyph_box, ink, finish)?,
            IndicatorKind::Location => {
                context.stroke_glyph(&LOCATION, glyph_box, ink, finish)?;
                context.fill_glyph(&LOCATION_DOT, glyph_box, ink)?;
            }
            IndicatorKind::Language if wide.is_none() => {
                let cross = match look.spec.orientation() {
                    Orientation::Horizontal => bounds.height(),
                    Orientation::Vertical => bounds.width(),
                };
                let letters = shown.language.as_ref().map(|language| language_letters(language.letters.as_str(), cross));
                let letters = letters.unwrap_or_default();
                return context.draw_text(&letters, TextStyle::Label, bounds, ink, TextAlignment::Center);
            }
            IndicatorKind::Language => {}
        }
        if let Some((_, room)) = wide {
            let words = indicator_short(self.kind, &shown, look.catalog);
            context.draw_text(&words, TextStyle::Caption, room, palette.text_secondary, TextAlignment::Leading)?;
        }
        Ok(())
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenPrivacy(self.kind)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::language_letters;

    #[test]
    fn a_narrow_cell_shows_two_letters_and_a_wider_one_three() {
        assert_eq!(language_letters("FRA", 24.0), "FR");
        assert_eq!(language_letters("FRA", 27.9), "FR");
        assert_eq!(language_letters("FRA", 28.0), "FRA");
        assert_eq!(language_letters("ENG", 40.0), "ENG");
        assert_eq!(language_letters("E", 40.0), "E");
    }
}
