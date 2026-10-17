//! The Notifications element: a bell in a square cell by the clock. A click
//! opens Windows' own notification center; Hexway reads no notification and
//! draws no count. Quiet mode and Focus slash the bell and dim it; a Wide bar
//! gives it a row with its words.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::controls::centred_box;
use crate::ui::copy::{NOTIFICATIONS, quiet_words};
use crate::ui::glyphs::shell_glyphs::{BELL, BELL_SLASH};
use crate::ui::status::QuietShown;
use crate::ui::widget::{Widget, WidgetAction};

/// The bell's side, and where a Wide row's glyph and words sit from the
/// element's start.
const GLYPH: f32 = 20.0;
const WIDE_GLYPH_LEFT: f32 = 10.0;
const WIDE_WORDS: (f32, f32) = (40.0, 8.0);

pub(in crate::ui) struct Bell {
    quiet: Rc<Cell<QuietShown>>,
}

impl Bell {
    pub(in crate::ui) fn new(quiet: Rc<Cell<QuietShown>>) -> Bell {
        Bell { quiet }
    }
}

/// A Wide row's glyph box in an element of `bounds`, and the room for its
/// words.
pub(in crate::ui) fn bell_wide_row(bounds: LogicalRect) -> (LogicalRect, LogicalRect) {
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

impl Widget for Bell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let look = frame.look;
        let palette = look.palette;
        let quiet = self.quiet.get();
        let calmed = quiet != QuietShown::Off;
        let finish = if look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let ink = if calmed { palette.text_tertiary } else { palette.text_secondary };
        let wide = look.spec.is_wide().then(|| bell_wide_row(frame.bounds));
        let glyph_box = wide.map_or_else(|| centred_box(frame.bounds, GLYPH), |(glyph, _)| glyph);
        context.stroke_glyph(&BELL, glyph_box, ink, finish)?;
        if calmed {
            context.stroke_glyph(&BELL_SLASH, glyph_box, ink, finish)?;
        }
        if let Some((_, room)) = wide {
            let words = quiet_words(quiet, look.catalog).unwrap_or_else(|| look.catalog.text(NOTIFICATIONS).to_owned());
            context.draw_text(&words, TextStyle::Caption, room, palette.text_secondary, TextAlignment::Leading)?;
        }
        Ok(())
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenNotifications
    }
}
