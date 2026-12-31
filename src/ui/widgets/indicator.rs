//! One of Hexway's own indicators, closing the tray group: the microphone,
//! the camera or the location in use, or the input language's letters. Each
//! is its own cell in the primary text colour with no plate at rest and no
//! orange: its presence is the signal. A click on a device opens the matching
//! page of Windows' settings, and on the letters takes the next layout.
//! Two installed layouts of one language are told apart by the keyboard's
//! country under the letters. Its words are on the hover card.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{Orientation, WidgetFrame};
use crate::ui::controls::centred_box;
use crate::ui::glyphs::shell_glyphs::{CAMERA, CONSOLE_MICROPHONE, LOCATION, LOCATION_DOT, MICROPHONE};
use crate::ui::status::{IndicatorKind, IndicatorsShown};
use crate::ui::widget::{Widget, WidgetAction};

/// The glyph's side.
const GLYPH: f32 = 16.0;
/// Under this cross a language shows two letters.
const THREE_LETTER_CROSS: f32 = 28.0;
/// The cell height the letters and the keyboard under them need.
const TWO_LINES: f32 = 28.0;
const LINE: f32 = 14.0;

/// Whether a cell `height` high holds the keyboard under the letters; a lower
/// one has both on one line.
pub(in crate::ui) fn two_lines_fit(height: f32) -> bool {
    height >= TWO_LINES
}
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
                let language = shown.language.as_ref();
                let raw = language.map_or("", |language| language.letters.as_str());
                let keyboard = language.and_then(|language| language.keyboard.as_ref());
                let stacked = two_lines_fit(bounds.height());
                let letters = if look.spec.has_tray_grid() {
                    grid_letters(raw, &|text| context.measure_text(text, TextStyle::Label).width)
                } else {
                    // A cell of one line is widened for both, so keeps three.
                    let room = if keyboard.is_some() && !stacked { THREE_LETTER_CROSS } else { cross };
                    language_letters(raw, room)
                };
                let Some(keyboard) = keyboard else {
                    return context.draw_text(&letters, TextStyle::Label, bounds, ink, TextAlignment::Center);
                };
                if !stacked {
                    let both = format!("{letters} {}", keyboard.as_str());
                    return context.draw_text(&both, TextStyle::Label, bounds, ink, TextAlignment::Center);
                }
                let top = bounds.top + (bounds.height() - LINE * 2.0) / 2.0;
                let line = |top| LogicalRect { top, bottom: top + LINE, ..bounds };
                context.draw_text(&letters, TextStyle::Label, line(top), ink, TextAlignment::Center)?;
                let under = palette.text_secondary;
                context.draw_text(keyboard.as_str(), TextStyle::Label, line(top + LINE), under, TextAlignment::Center)
            }
        }
    }

    fn on_click(&self) -> WidgetAction {
        match self.kind {
            IndicatorKind::Language => WidgetAction::NextKeyboardLayout,
            IndicatorKind::Microphone | IndicatorKind::Camera | IndicatorKind::Location => WidgetAction::OpenPrivacy(self.kind),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Indicator, grid_letters, language_letters, two_lines_fit};
    use crate::ui::status::IndicatorKind;
    use crate::ui::widget::{Widget, WidgetAction};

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

    #[test]
    fn the_keyboard_stands_under_the_letters_where_the_cell_is_high_enough() {
        assert!(two_lines_fit(28.0) && two_lines_fit(40.0));
        assert!(!two_lines_fit(24.0), "a thin islands bar");
    }

    #[test]
    fn a_click_on_the_letters_takes_the_next_layout_and_on_a_device_opens_its_page() {
        let click = |kind| Indicator::new(kind, Default::default()).on_click();
        assert_eq!(click(IndicatorKind::Language), WidgetAction::NextKeyboardLayout);
        assert_eq!(click(IndicatorKind::Camera), WidgetAction::OpenPrivacy(IndicatorKind::Camera));
    }
}
