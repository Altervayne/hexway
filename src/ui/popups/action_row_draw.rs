//! A flyout's action row: its label, or the question of the confirm open on
//! it (on more than one line when it needs them), what it cannot do and why
//! under it, and the confirm's two measured buttons.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};

impl WindowFlyout {
    /// Draw the action row at `index`: `head` is its first line, `bounds`
    /// all of it; `noted` says it carries a note.
    pub(super) fn draw_action_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        (head, bounds): (LogicalRect, LogicalRect),
        label: &str,
        noted: bool,
    ) -> Result<(), RenderError> {
        let confirm = self.confirm.as_ref().filter(|confirm| confirm.row == index);
        let enabled = !noted;
        let label_box = LogicalRect {
            left: head.left + 12.0,
            right: head.right - 8.0,
            ..head
        };
        let ink = if enabled {
            palette.text_primary
        } else {
            palette.text_disabled
        };
        let question = self.question_lines(index);
        match confirm {
            Some(_) if question.len() > 1 => {
                for (line_index, line) in question.iter().enumerate() {
                    let top = head.top + 2.0 + line_index as f32 * 16.0;
                    let line_box = LogicalRect {
                        top,
                        bottom: top + 16.0,
                        ..label_box
                    };
                    context.draw_text(
                        line,
                        TextStyle::Caption,
                        line_box,
                        ink,
                        TextAlignment::Leading,
                    )?;
                }
            }
            Some(confirm) => context.draw_text(
                question.first().unwrap_or(&confirm.question),
                TextStyle::Caption,
                label_box,
                ink,
                TextAlignment::Leading,
            )?,
            None => context.draw_text(
                label,
                TextStyle::Body,
                label_box,
                ink,
                TextAlignment::Leading,
            )?,
        }
        if noted {
            for (line_index, line) in self.note_lines(index).iter().enumerate() {
                let top = head.bottom - 4.0 + line_index as f32 * 16.0;
                let note_box = LogicalRect {
                    left: head.left + 12.0,
                    top,
                    right: head.right - 8.0,
                    bottom: top + 18.0,
                };
                context.draw_text(
                    line,
                    TextStyle::Caption,
                    note_box,
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
        }
        if let Some(confirm) = confirm {
            let armed = confirm.arming.is_armed(Instant::now());
            let critical = if armed {
                palette.status_critical
            } else {
                palette.status_critical.with_alpha(0.5)
            };
            let (accept, cancel) = self.confirm_buttons(index, bounds);
            context.outline_shape(&self.plate(accept, 6.0), critical)?;
            context.draw_text(
                &self.fitted.accept.0,
                TextStyle::Caption,
                accept,
                critical,
                TextAlignment::Center,
            )?;
            context.fill_shape(
                &self.plate(cancel, 6.0),
                Fill::Solid(palette.surface_control),
            )?;
            context.draw_text(
                &self.fitted.cancel.0,
                TextStyle::Caption,
                cancel,
                palette.text_primary,
                TextAlignment::Center,
            )?;
        }
        Ok(())
    }
}
