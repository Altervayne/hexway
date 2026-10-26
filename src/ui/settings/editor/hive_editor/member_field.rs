//! A member's name field, drawn in place of its label while it is open: the
//! name typed, or its label with no name as the placeholder, as wide as the
//! hive's own name field.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::rows::RowId;
use super::draw::NAME_WIDTH;
use super::open_hive;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{FieldLook, draw_text_field};

impl SettingsView {
    /// The name field of the member on `row` over its label box `label`,
    /// while it is open. Returns whether it was drawn.
    pub(in crate::ui) fn draw_member_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: RowId,
        label: LogicalRect,
    ) -> Result<bool, RenderError> {
        let RowId::HiveMember(index) = row else {
            return Ok(false);
        };
        let Some(edit) = self.field.as_ref().filter(|field| field.row == Some(row)).map(|field| field.edit.clone()) else {
            return Ok(false);
        };
        let placeholder = open_hive(&self.model)
            .and_then(|hive| hive.members.get(index))
            .map(|member| member.label.clone())
            .unwrap_or_default();
        let field = LogicalRect {
            top: label.top - 4.0,
            right: (label.left + NAME_WIDTH).min(label.right),
            bottom: label.bottom + 4.0,
            ..label
        };
        let look = FieldLook {
            text: edit.text(),
            placeholder: &placeholder,
            editing: Some(&edit),
            refused: false,
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        self.caret = draw_text_field(context, palette, self.style, field, &look)?;
        self.field_hit(context, palette, field, row, false)?;
        Ok(true)
    }
}
