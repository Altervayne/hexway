//! A flyout's action row: its label, its access key's underline (when
//! Windows underlines access keys) and, on a row that opens a submenu, a
//! chevron; or the question of the
//! confirm open on it (on more than one line when it needs them), what it
//! cannot do and why under it, and the confirm's two measured buttons.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_access_underline;
use crate::ui::copy::Access;
use crate::ui::glyphs::glyph_edit::CHEVRON_RIGHT;

/// The chevron at the end of a row that opens a list of its own.
const CHEVRON: f32 = 16.0;

impl WindowFlyout {
    /// Draw the action row at `index`: `head` is its first line, `bounds`
    /// all of it; `noted` says it carries a note.
    pub(super) fn draw_action_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        (head, bounds): (LogicalRect, LogicalRect),
        (label, access, opens): (&str, Option<Access>, bool),
        noted: bool,
    ) -> Result<(), RenderError> {
        let confirm = self.confirm.as_ref().filter(|confirm| confirm.row == index);
        let enabled = !noted;
        let act = match &self.rows[index] {
            FlyoutRow::Action { action, .. } => action.window_act(),
            _ => None,
        };
        let marked = self.selected == Some(index);
        let line = match &self.rows[index] {
            FlyoutRow::Action { action, .. } => self.app_line(*action).filter(|_| !opens),
            _ => None,
        };
        let label_end = match (act, line) {
            (Some(act), _) => self.draw_window_act(context, palette, (act, enabled, marked), head)?,
            (None, Some(line)) => self.draw_app_line(context, palette, (line, enabled, marked), head)?,
            (None, None) => head.right - if opens { 8.0 + CHEVRON } else { 8.0 },
        };
        let label_box = LogicalRect {
            left: head.left + self.label_inset(),
            right: label_end,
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
            None => {
                context.draw_text(label, TextStyle::Body, label_box, ink, TextAlignment::Leading)?;
                if let Some(at) = self.underline_at(access) {
                    draw_access_underline(context, (label, at), (label_box, TextStyle::Body), ink)?;
                }
                if opens {
                    let middle = (head.top + head.bottom) / 2.0;
                    let chevron = LogicalRect {
                        left: head.right - 8.0 - CHEVRON,
                        top: middle - CHEVRON / 2.0,
                        right: head.right - 8.0,
                        bottom: middle + CHEVRON / 2.0,
                    };
                    context.stroke_glyph(&CHEVRON_RIGHT, chevron, ink, self.finish())?;
                }
            }
        }
        if noted {
            for (line_index, line) in self.note_lines(index).iter().enumerate() {
                let top = head.bottom - 4.0 + line_index as f32 * 16.0;
                let note_box = LogicalRect {
                    left: head.left + self.label_inset(),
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
