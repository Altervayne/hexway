//! The ask before a run, drawn in its own layer above the page over a scrim:
//! the question, why it asks, every step numbered and in full (a step that
//! cannot be undone in the critical colour), then its buttons. A click on the
//! scrim cancels, a click on the plate does nothing.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LayerKey, LayerSpec, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::start::ask_layout::{DIALOG_PADDING, LINE_HEIGHT, LIST_TOP};
use crate::ui::start::run_dialog::INTRO_LINE_HEIGHT;
use crate::ui::start::start_copy::{ASK_CUE_END, ASK_CUE_MORE, ASK_CUE_MORE_TO_TRUST};
use crate::ui::start::{Start, Target};

const ASK_SCRIM_KEY: LayerKey = LayerKey(15);
pub(in crate::ui::start) const ASK_KEY: LayerKey = LayerKey(16);
/// Room around the dialog in its layer for its shadow.
const ASK_MARGIN: f32 = 24.0;

impl Start {
    /// The scrim and the dialog's layer, while an ask is open.
    pub(in crate::ui::start) fn ask_layers(&self, layers: &mut Vec<LayerSpec>, palette: &Palette) {
        let Some(dialog) = &self.runs.ask else {
            return;
        };
        let scrim = palette.surface_base.with_alpha(0.72);
        layers.push(LayerSpec::solid(
            ASK_SCRIM_KEY,
            scrim,
            self.scrim_rect(),
            0.0,
        ));
        let bounds = dialog.bounds;
        let layer = LogicalRect {
            left: bounds.left - ASK_MARGIN,
            top: bounds.top - ASK_MARGIN,
            right: bounds.right + ASK_MARGIN,
            bottom: bounds.bottom + ASK_MARGIN,
        };
        layers.push(LayerSpec::painted(ASK_KEY, layer, true));
    }

    /// Lay the ask out and record its controls for the pointer, above
    /// everything else.
    pub(in crate::ui::start) fn record_ask_hits(&mut self, context: &RenderContext<'_>) {
        if self.runs.ask.is_none() {
            return;
        }
        self.lay_out_ask(context);
        let scrim = self.scrim_rect();
        let Some(dialog) = &self.runs.ask else {
            return;
        };
        self.hits.push((scrim, Target::AskCancel));
        self.hits.push((dialog.bounds, Target::Plate));
        for (bounds, target, _) in &dialog.buttons {
            self.hits.push((*bounds, *target));
        }
    }

    /// Paint the dialog.
    pub(in crate::ui::start) fn draw_ask(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let Some(dialog) = &self.runs.ask else {
            return Ok(());
        };
        let bounds = dialog.bounds;
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: 12.0,
            },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 12.0 },
        };
        context.draw_shadow(
            &[plate],
            Shadow {
                offset: crate::render::LogicalPoint { x: 0.0, y: 8.0 },
                blur: 24.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        let frame = match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        };
        context.outline_shape(&plate, frame)?;
        let left = bounds.left + DIALOG_PADDING;
        let right = bounds.right - DIALOG_PADDING;
        let line = |top: f32, height: f32| LogicalRect {
            left,
            top,
            right,
            bottom: top + height,
        };
        let top = bounds.top + DIALOG_PADDING;
        context.draw_text(
            &dialog.title,
            TextStyle::BodyStrong,
            line(top, 22.0),
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        for (index, intro) in dialog.intro_lines.iter().enumerate() {
            context.draw_text(
                intro,
                TextStyle::Body,
                line(
                    top + 30.0 + index as f32 * INTRO_LINE_HEIGHT,
                    INTRO_LINE_HEIGHT,
                ),
                palette.text_secondary,
                TextAlignment::Leading,
            )?;
        }
        let list_top = bounds.top + LIST_TOP + dialog.intro_extra();
        let end = (dialog.scroll + dialog.shown_rows).min(dialog.rows.len());
        for (slot, row) in dialog.rows[dialog.scroll..end].iter().enumerate() {
            let row_top = list_top + slot as f32 * LINE_HEIGHT;
            let color = if row.critical {
                palette.status_critical
            } else {
                palette.text_primary
            };
            if row.first {
                context.draw_text(
                    &format!("{}.", row.step),
                    TextStyle::Caption,
                    LogicalRect {
                        right: left + 22.0,
                        ..line(row_top, LINE_HEIGHT)
                    },
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
            context.draw_text(
                &row.text,
                TextStyle::Caption,
                LogicalRect {
                    left: left + 26.0,
                    right: right - 8.0,
                    ..line(row_top, LINE_HEIGHT)
                },
                color,
                TextAlignment::Leading,
            )?;
        }
        if dialog.rows.len() > dialog.shown_rows {
            self.draw_ask_scroll_cue(context, palette, (list_top, right), end)?;
        }
        let destructive = dialog.rows.iter().any(|row| row.critical);
        for (button, target, label) in &dialog.buttons {
            let hovered = self.hover == Some(*target);
            let pressed = self.pressed == Some(*target);
            let shape = match self.style {
                BarStyle::Premium => Shape::RoundedRect {
                    bounds: *button,
                    radius: 6.0,
                },
                BarStyle::Console => Shape::Chamfer {
                    bounds: *button,
                    cut: 4.0,
                },
            };
            let fill = if pressed {
                palette.surface_pressed
            } else if hovered {
                palette.plate_hover
            } else {
                palette.surface_control
            };
            context.fill_shape(&shape, Fill::Solid(fill))?;
            let runs = *target == Target::AskRun;
            let unread = *target == Target::AskTrust && !dialog.seen_end;
            let text_color = if runs && destructive {
                context.outline_shape(&shape, palette.status_critical)?;
                palette.status_critical
            } else if unread {
                palette.text_disabled
            } else {
                palette.text_primary
            };
            context.draw_text(
                label,
                TextStyle::Caption,
                *button,
                text_color,
                TextAlignment::Center,
            )?;
        }
        Ok(())
    }

    /// While the list scrolls: a thin scroll bar beside it, and on the button
    /// row which steps are in view and that there is more, with what reading
    /// on lets Trust be taken.
    fn draw_ask_scroll_cue(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (list_top, right): (f32, f32),
        end: usize,
    ) -> Result<(), RenderError> {
        let Some(dialog) = &self.runs.ask else {
            return Ok(());
        };
        let total = dialog.rows.len() as f32;
        let track_height = dialog.shown_rows as f32 * LINE_HEIGHT;
        let track = LogicalRect {
            left: right - 3.0,
            top: list_top,
            right,
            bottom: list_top + track_height,
        };
        context.fill_rect(track, palette.surface_control)?;
        let thumb_top = list_top + track_height * dialog.scroll as f32 / total;
        let thumb_height = (track_height * dialog.shown_rows as f32 / total).max(8.0);
        let thumb = LogicalRect {
            top: thumb_top,
            bottom: (thumb_top + thumb_height).min(track.bottom),
            ..track
        };
        context.fill_rect(thumb, palette.stroke_strong)?;
        let first_step = dialog.rows[dialog.scroll].step;
        let last_step = dialog.rows[end - 1].step;
        let steps = dialog.ask.lines.len();
        let cue = if end < dialog.rows.len() {
            if dialog.ask.offers_trust {
                ASK_CUE_MORE_TO_TRUST
            } else {
                ASK_CUE_MORE
            }
        } else {
            ASK_CUE_END
        };
        let cue = self.catalog.fill(
            cue,
            [
                &first_step.to_string(),
                &last_step.to_string(),
                &steps.to_string(),
            ],
        );
        let buttons_left = dialog
            .buttons
            .iter()
            .map(|(bounds, ..)| bounds.left)
            .fold(dialog.bounds.right, f32::min);
        let cue_bounds = LogicalRect {
            left: dialog.bounds.left + DIALOG_PADDING,
            top: dialog.bounds.bottom - DIALOG_PADDING - 28.0 - 24.0,
            right: buttons_left.max(dialog.bounds.right - DIALOG_PADDING),
            bottom: dialog.bounds.bottom - DIALOG_PADDING - 28.0 - 4.0,
        };
        context.draw_text(
            &cue,
            TextStyle::Caption,
            cue_bounds,
            palette.text_secondary,
            TextAlignment::Leading,
        )
    }
}
