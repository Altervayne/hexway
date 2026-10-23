//! A context menu, painted into its own layer: a raised plate with its
//! shadow, rows of 36 (a glyph, the label, a check, the keys that do the
//! same at the row's end), separators, a locked row that says where it is
//! set, and the inline confirm a destructive row expands into. It opens at
//! the pointer and stays inside Start, opening upward when there is no room
//! below and wrapping into columns side by side when Start is too short for
//! its rows; the account's opens downward under the side panel's head. The
//! selected row takes the results' plate and rail; a selected row that is
//! off takes a neutral plate, so the keyboard still shows where it is, and
//! an off row's glyph dims with its label.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit};
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::{Start, Target};

const PADDING: f32 = 4.0;
const ROW: f32 = 36.0;
const LOCKED_ROW: f32 = 52.0;
const CONFIRM_EXTRA: f32 = 40.0;
const SEPARATOR: f32 = 9.0;
/// Room around the plate in its layer for its shadow.
pub(in crate::ui::start) const CONTEXT_MARGIN: f32 = 24.0;

impl Start {
    /// The open menu's plate and each row's box.
    pub(in crate::ui::start) fn context_menu_layout(
        &self,
    ) -> Option<(LogicalRect, Vec<LogicalRect>)> {
        let menu = self.arrange.menu.as_ref()?;
        let confirming = match &self.confirm {
            Some(confirm) => match confirm.place {
                ConfirmPlace::Context(row) => Some(row),
                _ => None,
            },
            None => None,
        };
        let mut heights = Vec::with_capacity(menu.rows.len());
        for (index, row) in menu.rows.iter().enumerate() {
            let mut height = if row.note.is_some() { LOCKED_ROW } else { ROW };
            if confirming == Some(index) {
                height += CONFIRM_EXTRA + self.arrange.menu_fit.stacked_extra();
            }
            let before = if row.separated && index > 0 { SEPARATOR } else { 0.0 };
            heights.push((before, height));
        }
        // Rows Start's height cannot hold wrap into columns side by side, so
        // every row stays reachable; a column never opens with a gap.
        let room = self.size.height - 16.0;
        let column_height = |column: &[(f32, f32)]| -> f32 {
            let gaps = column.iter().skip(1).map(|(before, _)| before).sum::<f32>();
            PADDING * 2.0 + gaps + column.iter().map(|(_, height)| height).sum::<f32>()
        };
        let tallest = |per_column: usize| heights.chunks(per_column).map(column_height).fold(0.0, f32::max);
        let mut per_column = heights.len().max(1);
        while per_column > 1 && tallest(per_column) > room {
            per_column = heights.len().div_ceil(heights.len().div_ceil(per_column) + 1);
        }
        let total = tallest(per_column);
        let width = self.arrange.menu_fit.context_width;
        let plate_width = width * heights.chunks(per_column).count() as f32;
        let left = menu.anchor.x.clamp(8.0, (self.size.width - 8.0 - plate_width).max(8.0));
        let below = menu.anchor.y;
        let top = if below + total <= self.size.height - 8.0 {
            below
        } else {
            (menu.anchor.y - total).max(8.0)
        };
        let plate = LogicalRect {
            left: left.round(),
            top: top.round(),
            right: left.round() + plate_width,
            bottom: top.round() + total,
        };
        let mut rows = Vec::with_capacity(heights.len());
        for (column, stack) in heights.chunks(per_column).enumerate() {
            let column_left = plate.left + column as f32 * width;
            let mut y = plate.top + PADDING;
            for (index, (before, height)) in stack.iter().enumerate() {
                y += if index > 0 { *before } else { 0.0 };
                rows.push(LogicalRect {
                    left: column_left + PADDING,
                    top: y,
                    right: column_left + width - PADDING,
                    bottom: y + height,
                });
                y += height;
            }
        }
        Some((plate, rows))
    }

    /// The menu, for the pointer, above everything under it.
    pub(super) fn record_context_menu_hits(&mut self) {
        let Some((plate, rows)) = self.context_menu_layout() else {
            return;
        };
        self.hits.push((plate, Target::ContextPlate));
        for (index, row) in rows.into_iter().enumerate() {
            let confirming = matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Context(index));
            let head = LogicalRect {
                bottom: row.top + ROW,
                ..row
            };
            self.hits.push((head, Target::ContextRow(index)));
            if confirming {
                let (accept, cancel) = self.menu_confirm_buttons(head);
                self.hits.push((accept, Target::ConfirmYes));
                self.hits.push((cancel, Target::ConfirmNo));
            }
        }
    }

    pub(super) fn draw_context_menu(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let (Some((plate, rows)), Some(menu)) =
            (self.context_menu_layout(), self.arrange.menu.as_ref())
        else {
            return Ok(());
        };
        let shape = self.plate_shape(plate, 8.0);
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 4.0 },
                blur: 12.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_subtle)?;
        let pixel = context.dpi_scale().device_pixel();
        for (index, (row, bounds)) in menu.rows.iter().zip(rows).enumerate() {
            // A column's first row takes no line above it.
            if row.separated && index > 0 && bounds.top > plate.top + PADDING {
                let line = LogicalRect {
                    left: bounds.left - PADDING + 1.0,
                    top: bounds.top - 5.0,
                    right: bounds.right + PADDING - 1.0,
                    bottom: bounds.top - 5.0 + pixel,
                };
                context.fill_rect(line, palette.stroke_subtle)?;
            }
            let head = LogicalRect {
                bottom: bounds.top + ROW,
                ..bounds
            };
            let middle = (head.top + head.bottom) / 2.0;
            let enabled = row.action.is_some();
            if menu.selected == Some(index) && !enabled {
                context.fill_shape(&self.plate_shape(bounds, 6.0), Fill::Solid(palette.surface_control))?;
                let center = (bounds.top + bounds.bottom) / 2.0;
                let rail = LogicalRect {
                    left: bounds.left,
                    top: center - 8.0,
                    right: bounds.left + 3.0,
                    bottom: center + 8.0,
                };
                context.fill_shape(&Shape::RoundedRect { bounds: rail, radius: 1.5 }, Fill::Solid(palette.text_tertiary))?;
            }
            if menu.selected == Some(index) && enabled {
                context.fill_shape(
                    &self.plate_shape(head, 6.0),
                    Fill::Solid(palette.accent_wash),
                )?;
                let rail = LogicalRect {
                    left: head.left,
                    top: middle - 8.0,
                    right: head.left + 3.0,
                    bottom: middle + 8.0,
                };
                context.fill_shape(
                    &Shape::RoundedRect {
                        bounds: rail,
                        radius: 1.5,
                    },
                    Fill::Solid(palette.accent),
                )?;
            }
            let text_color = if enabled {
                palette.text_primary
            } else {
                palette.text_disabled
            };
            let glyph = row.glyph.or(row.checked.then_some(&glyph_edit::CHECK));
            if let Some(glyph) = glyph {
                let glyph_box = LogicalRect {
                    left: head.left + 12.0,
                    top: middle - 8.0,
                    right: head.left + 28.0,
                    bottom: middle + 8.0,
                };
                let ink = if enabled { palette.text_secondary } else { palette.text_disabled };
                draw_listed_glyph(context, glyph, glyph_box, ink, self.finish())?;
            }
            // A row with a glyph of its own shows its check at the far end.
            if row.checked && row.glyph.is_some() {
                let check = LogicalRect {
                    left: head.right - 28.0,
                    top: middle - 8.0,
                    right: head.right - 12.0,
                    bottom: middle + 8.0,
                };
                context.stroke_glyph(&glyph_edit::CHECK, check, palette.accent, self.finish())?;
            }
            let label = LogicalRect {
                left: head.left + 40.0,
                ..head
            };
            let confirm = self
                .confirm
                .as_ref()
                .filter(|confirm| confirm.place == ConfirmPlace::Context(index));
            let text = confirm.map_or(row.label.as_str(), |confirm| confirm.question.as_str());
            context.draw_text(
                text,
                TextStyle::Body,
                label,
                text_color,
                TextAlignment::Leading,
            )?;
            if let Some(chord) = &row.chord {
                let keys = LogicalRect {
                    right: head.right - 12.0,
                    ..label
                };
                context.draw_text(chord, TextStyle::Caption, keys, palette.text_tertiary, TextAlignment::Trailing)?;
            }
            if let Some(note) = &row.note {
                let note_box = LogicalRect {
                    left: head.left + 40.0,
                    top: head.bottom - 4.0,
                    right: head.right - 8.0,
                    bottom: head.bottom + 14.0,
                };
                context.draw_text(
                    note,
                    TextStyle::Caption,
                    note_box,
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
            if let Some(confirm) = confirm {
                let armed = confirm.is_armed(Instant::now());
                let critical = if armed {
                    palette.status_critical
                } else {
                    palette.status_critical.with_alpha(0.5)
                };
                let (accept, cancel) = self.menu_confirm_buttons(head);
                context.outline_shape(&self.plate_shape(accept, 6.0), critical)?;
                let fit = &self.arrange.menu_fit;
                context.draw_text(
                    &fit.accept.0,
                    TextStyle::Caption,
                    accept,
                    critical,
                    TextAlignment::Center,
                )?;
                context.fill_shape(
                    &self.plate_shape(cancel, 6.0),
                    Fill::Solid(palette.surface_control),
                )?;
                context.draw_text(
                    &fit.cancel.0,
                    TextStyle::Caption,
                    cancel,
                    palette.text_primary,
                    TextAlignment::Center,
                )?;
            }
        }
        Ok(())
    }
}

impl Start {
    /// A menu confirm's two buttons, under the row's head.
    fn menu_confirm_buttons(&self, head: LogicalRect) -> (LogicalRect, LogicalRect) {
        self.arrange
            .menu_fit
            .buttons(head.left + 8.0, head.bottom + 6.0)
    }
}
