//! The Start button's glyphs and letters: Hexway's glyphs in the picker's
//! order, on cells at the picker's pitch, the one shown ringed in the
//! accent; and a field for one or two letters, applied on Enter.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use super::super::super::outcome::SettingsOutcome;
use super::super::super::rows::RowId;
use super::super::super::target::Target;
use crate::config::{BarStyle, TileIcon};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext};
use crate::ui::controls::{FieldLook, draw_text_field};
use crate::ui::copy::Phrase;
use crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS;

/// A glyph's cell, and the pitch cells sit at.
const CELL: f32 = 40.0;
const PITCH: f32 = 46.0;
/// The glyph inside its cell.
const GLYPH_INSET: f32 = 10.0;

/// How many cells a row of `room` takes.
fn columns(room: f32) -> usize {
    (((room + PITCH - CELL) / PITCH).floor() as usize).max(1)
}

/// The grid's height in `room`.
pub(super) fn grid_height(room: f32) -> f32 {
    let rows = GLYPH_TOKENS.len().div_ceil(columns(room));
    rows as f32 * PITCH - (PITCH - CELL)
}

/// Whether `text` is one or two letters or digits.
pub(in crate::ui) fn letters_of(text: &str) -> Option<String> {
    let text = text.trim();
    let count = text.chars().count();
    let fits = (1..=2).contains(&count) && text.chars().all(char::is_alphanumeric);
    fits.then(|| text.to_owned())
}

impl SettingsView {
    /// Draw the glyphs in `bounds`, recording each cell.
    pub(super) fn draw_glyph_grid(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let shown = match &self.model.settings.look.start_button.icon {
            Some(TileIcon::Glyph(token)) => Some(token.clone()),
            _ => None,
        };
        let columns = columns(bounds.width());
        let finish = match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        };
        for (index, (token, glyph)) in GLYPH_TOKENS.iter().enumerate() {
            let (column, line) = ((index % columns) as f32, (index / columns) as f32);
            let cell = LogicalRect {
                left: bounds.left + column * PITCH,
                top: bounds.top + line * PITCH,
                right: bounds.left + column * PITCH + CELL,
                bottom: bounds.top + line * PITCH + CELL,
            };
            let target = Target::Line(RowId::StartButtonGlyphs, index);
            let hovered = self.hover == Some(target) || self.pressed == Some(target);
            let plate = self.plate(cell, 6.0);
            let fill = if hovered { palette.plate_hover } else { palette.surface_control };
            context.fill_shape(&plate, Fill::Solid(fill))?;
            if shown.as_deref() == Some(*token) {
                context.outline_shape(&plate, palette.accent)?;
            }
            let glyph_box = LogicalRect {
                left: cell.left + GLYPH_INSET,
                top: cell.top + GLYPH_INSET,
                right: cell.right - GLYPH_INSET,
                bottom: cell.bottom - GLYPH_INSET,
            };
            let ink = if disabled { palette.text_disabled } else { palette.text_primary };
            context.stroke_glyph(glyph, glyph_box, ink, finish)?;
            if self.shows_focus(target) {
                crate::ui::controls::draw_focus_ring(context, palette, self.style, cell, 6.0)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
    }

    /// Draw the letters field in `bounds`.
    pub(super) fn draw_letters_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let id = RowId::StartButtonLetters;
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let text = self.letters_text();
        let look = FieldLook {
            text: &text,
            placeholder: "",
            editing,
            refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, bounds, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, bounds, id, disabled)
    }

    /// The letters the button shows, or nothing when it shows none.
    pub(in crate::ui) fn letters_text(&self) -> String {
        match &self.model.settings.look.start_button.icon {
            Some(TileIcon::Letters(letters)) => letters.clone(),
            _ => String::new(),
        }
    }

    /// The step the letters typed make: `None` when they change nothing.
    pub(in crate::ui) fn apply_letters(&mut self, text: &str) -> Option<SettingsOutcome> {
        if text.trim().is_empty() || text.trim() == self.letters_text() {
            return None;
        }
        match letters_of(text) {
            Some(letters) => Some(self.commit_icon(TileIcon::Letters(letters))),
            None => {
                let refusal = Phrase::new(copy::START_BUTTON_LETTERS_REFUSED);
                self.note = Some((RowId::StartButtonLetters, refusal));
                Some(SettingsOutcome::redraw(true))
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{grid_height, letters_of};

    #[test]
    fn letters_are_one_or_two_and_the_grid_wraps_to_its_room() {
        assert_eq!(letters_of(" Hx "), Some("Hx".to_owned()));
        assert_eq!(letters_of("Hex"), None);
        assert_eq!(letters_of("H x"), None);
        assert_eq!(letters_of("7"), Some("7".to_owned()));
        assert_eq!(grid_height(46.0 * 12.0), 3.0 * 46.0 - 6.0, "25 glyphs, 12 a row");
        assert!(grid_height(200.0) > grid_height(600.0));
    }
}
