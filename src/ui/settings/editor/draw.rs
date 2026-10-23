//! Drawing the editors' controls in their row's box: a field (with Browse
//! for a path), a list, a step's glyph buttons, the kind chips, the zone
//! picker and the layout stage.

// -- Crate Imports --
use super::rows::EditorRow;
use super::size::{BROWSE_GAP, FIELD_WIDTH, browse_width};
use super::values::editor_text;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{
    ButtonKind, FIELD_HEIGHT, FieldLook, SMALL_BUTTON_HEIGHT, draw_text_field,
};
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::layout::RowLayout;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::rows::{Control, RowId};
use crate::ui::settings::target::Target;

impl SettingsView {
    /// Draw `row`'s control when it is one of the editors'; returns whether
    /// it was.
    pub(in crate::ui) fn draw_editor_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        let id = row.spec.id;
        match row.spec.control {
            Control::TextField => self.draw_editor_field(context, palette, id, bounds)?,
            Control::PathField(_) => {
                let measure = |text: &str, style| context.measure_text(text, style).width;
                let browse = browse_width(&measure, self.catalog);
                let field_right =
                    (bounds.right - browse - BROWSE_GAP).min(bounds.left + FIELD_WIDTH);
                let field = LogicalRect {
                    right: field_right,
                    bottom: bounds.top + FIELD_HEIGHT,
                    ..bounds
                };
                self.draw_editor_field(context, palette, id, field)?;
                let button = LogicalRect {
                    left: field_right + BROWSE_GAP,
                    top: bounds.top + ((FIELD_HEIGHT - SMALL_BUTTON_HEIGHT) / 2.0).floor(),
                    right: field_right + BROWSE_GAP + browse,
                    bottom: bounds.top
                        + ((FIELD_HEIGHT - SMALL_BUTTON_HEIGHT) / 2.0).floor()
                        + SMALL_BUTTON_HEIGHT,
                };
                let browse_button = RowButton {
                    label: self.catalog.text(copy::BROWSE_BUTTON),
                    target: Target::Browse(id),
                    kind: ButtonKind::Plain,
                    disabled: false,
                };
                self.draw_row_button(context, palette, button, browse_button)?;
            }
            Control::Choices if matches!(id, RowId::Editor(_)) => self.draw_choices(context, palette, id, bounds)?,
            Control::StepHead => self.draw_step_head(context, palette, row, bounds)?,
            Control::StepActions => match id {
                RowId::Editor(EditorRow::StepActions(index)) => {
                    let count = self.model.editor.open_routine().map_or(0, |routine| routine.steps.len());
                    self.draw_step_actions(context, palette, bounds, (index, count))?;
                }
                RowId::Editor(EditorRow::Pause(index)) => self.draw_pause_answers(context, palette, bounds, index)?,
                _ => {}
            },
            Control::KindChips => {
                let after = match id {
                    RowId::Editor(EditorRow::AfterChips(index)) => Some(index),
                    _ => None,
                };
                self.draw_kind_chips(context, palette, bounds, after)?;
            }
            Control::Button(_) if id == RowId::Editor(EditorRow::Running) => {
                let by = bounds.top - row.control.top;
                let card = crate::ui::settings::content_draw::shifted(row.bounds, by);
                self.draw_running_rail(context, palette, card)?;
                return Ok(false);
            }
            Control::ZonePicker => self.draw_zone_picker(context, palette, bounds)?,
            Control::LayoutStage => self.draw_layout_stage(context, palette, bounds)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A field of the editors: what is being typed, else what the record
    /// holds.
    fn draw_editor_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let current = match id {
            // A routine not written yet shows what it is called until then.
            RowId::Editor(EditorRow::Name) if self.model.editor.view.selected.is_none() => {
                super::words::record_name(&self.model.editor, self.catalog)
            }
            _ => editor_text(&self.model.editor, id),
        };
        let look = FieldLook {
            text: &current,
            placeholder: "",
            editing,
            refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, bounds, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, bounds, id, false)
    }
}
