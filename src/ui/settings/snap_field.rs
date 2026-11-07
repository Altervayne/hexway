//! The field after the countdown's choices, where a countdown of the person's
//! own is written: whole seconds, 0 to 30, with the unit after it. It shows
//! while a value of the person's own stands and while the last choice has it
//! open; typing writes nothing until Enter or the focus leaves.

// -- Crate Imports --
use super::SettingsView;
use super::rows::RowId;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{FIELD_HEIGHT, FieldLook, draw_text_field};

/// The field's width, and the unit after it.
const FIELD_WIDTH: f32 = 48.0;
const UNIT: &str = "s";

/// The room the field and its unit take after the choices, with the gap
/// before them.
pub(super) fn field_room(measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    8.0 + FIELD_WIDTH + (6.0 + measure(UNIT, TextStyle::Caption)).ceil()
}

impl SettingsView {
    /// The countdown's field and its unit, from `left` in `row`.
    pub(super) fn draw_countdown_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        (row, disabled): (LogicalRect, bool),
    ) -> Result<(), RenderError> {
        let field = LogicalRect { left, top: row.top, right: left + FIELD_WIDTH, bottom: row.top + FIELD_HEIGHT };
        let current = self.countdown_text();
        let editing = self.field.as_ref().filter(|edit| edit.row == Some(RowId::Countdown)).map(|edit| &edit.edit);
        let look = FieldLook {
            text: &current,
            placeholder: "",
            editing,
            refused: self.note.as_ref().is_some_and(|(noted, _)| *noted == RowId::Countdown),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        let unit = LogicalRect { left: field.right + 6.0, right: row.right, ..field };
        context.draw_text(UNIT, TextStyle::Caption, unit, palette.text_tertiary, TextAlignment::Leading)?;
        self.field_hit(context, palette, field, RowId::Countdown, disabled)
    }
}
