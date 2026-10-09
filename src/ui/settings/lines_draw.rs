//! A list row's lines: every `config.ini` lock with the line that sets it,
//! or every folder Hexway uses, each with its Open.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::LINE_ROW;
use super::copy;
use super::layout::RowLayout;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, button_width};

impl SettingsView {
    /// A list row's lines, each with its action.
    pub(in crate::ui) fn draw_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let id = row.spec.id;
        let catalog = self.catalog;
        let open = catalog.text(copy::OPEN);
        let lines: Vec<(String, String, &str)> = match id {
            RowId::Locks => self
                .model
                .settings
                .locks()
                .iter()
                .map(|lock| {
                    let number = lock.line_number.to_string();
                    (
                        lock.text(),
                        catalog.fill(copy::LINE_NUMBER, [&number]),
                        open,
                    )
                })
                .collect(),
            _ => self
                .model
                .folders
                .iter()
                .map(|folder| {
                    (
                        catalog.text(folder.kind.name()).to_owned(),
                        folder.path.clone(),
                        open,
                    )
                })
                .collect(),
        };
        if lines.is_empty() {
            let line = LogicalRect {
                bottom: bounds.top + LINE_ROW,
                ..bounds
            };
            return context.draw_text(
                catalog.text(copy::NO_LOCKS),
                TextStyle::Caption,
                line,
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        for (index, (text, detail, action)) in lines.iter().enumerate() {
            let top = bounds.top + index as f32 * LINE_ROW;
            let line = LogicalRect {
                top,
                bottom: top + LINE_ROW,
                ..bounds
            };
            let action_width = button_width(context, action, true);
            let button = LogicalRect {
                left: line.right - action_width,
                top: top + 6.0,
                right: line.right,
                bottom: top + 30.0,
            };
            self.draw_row_button(
                context,
                palette,
                button,
                RowButton {
                    label: action,
                    target: Target::Line(id, index),
                    kind: ButtonKind::Plain,
                    disabled: false,
                },
            )?;
            let words = LogicalRect {
                right: button.left - 12.0,
                bottom: top + 20.0,
                top: top + 2.0,
                ..line
            };
            context.draw_text(
                text,
                TextStyle::Caption,
                words,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            let under = LogicalRect {
                top: top + 18.0,
                bottom: top + 34.0,
                ..words
            };
            context.draw_text(
                detail,
                TextStyle::Caption,
                under,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }
}
