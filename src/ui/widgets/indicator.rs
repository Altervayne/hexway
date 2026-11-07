//! One of Hexway's own indicators, closing the tray group: the microphone,
//! the camera or the location in use, or the input language's letters. Each
//! is its own cell in the primary text colour with no plate at rest and no
//! orange: its presence is the signal. A click opens the matching page of
//! Windows' settings. Its words are on the hover card.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{Orientation, WidgetFrame};
use crate::ui::controls::centred_box;
use crate::ui::glyphs::shell_glyphs::{CAMERA, CONSOLE_MICROPHONE, LOCATION, LOCATION_DOT, MICROPHONE};
use crate::ui::status::{IndicatorKind, IndicatorsShown};
use crate::ui::widget::{Widget, WidgetAction};

/// The glyph's side.
const GLYPH: f32 = 16.0;
/// Under this cross a language shows two letters.
const THREE_LETTER_CROSS: f32 = 28.0;
/// The room a Wide grid cell's 28 DIP plate leaves its letters.
pub(super) const GRID_LETTERS_ROOM: f32 = 26.0;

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

/// The letters a Wide grid cell shows: all three when `width_of` says they
/// fit its room, else two.
pub(super) fn grid_letters(letters: &str, width_of: &dyn Fn(&str) -> f32) -> String {
    let three = language_letters(letters, THREE_LETTER_CROSS);
    if width_of(&three) <= GRID_LETTERS_ROOM { three } else { language_letters(letters, THREE_LETTER_CROSS - 1.0) }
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
        let glyph_box = centred_box(bounds, GLYPH);
        let finish = if look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let ink = palette.text_primary;
        match self.kind {
            IndicatorKind::Microphone if look.spec.is_console() => context.stroke_glyph(&CONSOLE_MICROPHONE, glyph_box, ink, finish),
            IndicatorKind::Microphone => context.stroke_glyph(&MICROPHONE, glyph_box, ink, finish),
            IndicatorKind::Camera => context.stroke_glyph(&CAMERA, glyph_box, ink, finish),
            IndicatorKind::Location => {
                context.stroke_glyph(&LOCATION, glyph_box, ink, finish)?;
                context.fill_glyph(&LOCATION_DOT, glyph_box, ink)
            }
            IndicatorKind::Language => {
                let cross = match look.spec.orientation() {
                    Orientation::Horizontal => bounds.height(),
                    Orientation::Vertical => bounds.width(),
                };
                let raw = shown.language.as_ref().map_or("", |language| language.letters.as_str());
                let letters = if look.spec.has_tray_grid() {
                    grid_letters(raw, &|text| context.measure_text(text, TextStyle::Label).width)
                } else {
                    language_letters(raw, cross)
                };
                context.draw_text(&letters, TextStyle::Label, bounds, ink, TextAlignment::Center)
            }
        }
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
    use super::{grid_letters, language_letters};

    #[test]
    fn a_grid_cell_shows_three_letters_when_they_fit_and_two_when_they_do_not() {
        let fits = |text: &str| text.len() as f32 * 8.0;
        assert_eq!(grid_letters("FRA", &fits), "FRA");
        assert_eq!(grid_letters("FRA", &|text: &str| text.len() as f32 * 9.0), "FR");
        assert_eq!(grid_letters("E", &fits), "E");
    }

    #[test]
    fn a_narrow_cell_shows_two_letters_and_a_wider_one_three() {
        assert_eq!(language_letters("FRA", 24.0), "FR");
        assert_eq!(language_letters("FRA", 27.9), "FR");
        assert_eq!(language_letters("FRA", 28.0), "FRA");
        assert_eq!(language_letters("ENG", 40.0), "ENG");
        assert_eq!(language_letters("E", 40.0), "E");
    }
}
