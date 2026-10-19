//! A preset of the person's own on Appearance, drawn: its name in a field
//! that renames it on Enter, then Use and Delete. Its label is its name and
//! its help says which built-in it starts from, or that it is in use.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::row_controls::RowButton;
use super::super::rows::RowId;
use super::super::target::Target;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, FIELD_HEIGHT, FieldLook, draw_text_field};

/// The name field's width, and the gap between the parts.
const NAME_WIDTH: f32 = 176.0;
const GAP: f32 = 8.0;

/// The room a preset row's control takes: its field and its two buttons.
pub(super) fn preset_row_size(
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let button = |label| (measure(catalog.text(label), TextStyle::Caption) + 24.0).ceil();
    let width = NAME_WIDTH + GAP * 2.0 + button(copy::USE_PRESET) + button(copy::DELETE_PRESET);
    ControlSize {
        width: room.min(width),
        height: FIELD_HEIGHT,
        forced_wide: false,
    }
}

impl SettingsView {
    /// Draw the user preset at `index`'s control in `bounds`.
    pub(super) fn draw_preset_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (index, bounds): (usize, LogicalRect),
    ) -> Result<(), RenderError> {
        let id = RowId::UserPreset(index);
        let field = LogicalRect {
            right: (bounds.left + NAME_WIDTH).min(bounds.right),
            bottom: bounds.top + FIELD_HEIGHT,
            ..bounds
        };
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let name = self.preset_name(index);
        let look = FieldLook {
            text: &name,
            placeholder: "",
            editing,
            refused: false,
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, false)?;
        let mut left = field.right + GAP;
        let top = bounds.top + (FIELD_HEIGHT - BUTTON_HEIGHT) / 2.0;
        for (action, label, kind) in [
            (0, copy::USE_PRESET, ButtonKind::Plain),
            (1, copy::DELETE_PRESET, ButtonKind::Critical),
        ] {
            let label = self.catalog.text(label);
            let width = crate::ui::controls::button_width(context, label, false);
            let button = LogicalRect {
                left,
                top,
                right: left + width,
                bottom: top + BUTTON_HEIGHT,
            };
            self.draw_row_button(
                context,
                palette,
                button,
                RowButton {
                    label,
                    target: Target::Line(id, action),
                    kind,
                    disabled: false,
                },
            )?;
            left = button.right + GAP;
        }
        Ok(())
    }
}
