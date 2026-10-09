//! Drawing a window list surface in the Start and flyout look: the raised
//! panel with its shadow in an 8 DIP margin (a rounded gradient plate with a
//! glass lip, or a chamfered console plate with corner brackets), then its
//! rows. The marked row takes the control plate; the active window's row a
//! neutral rail; a marked window row its close button; a menu row that cannot
//! act says why under it; a confirming row its question and two buttons. The
//! window and app rows are drawn in `flyout_row_draw`, and cards in
//! `card_draw`. A console panel's brackets take the accent once the surface
//! holds the focus.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::{FlyoutKind, MARGIN, WindowFlyout};
use super::flyout_input::confirm_buttons;
use super::rows::{FlyoutRow, ROW};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext,
    Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_edit::PLUS;

impl WindowFlyout {
    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }

    pub(super) fn plate(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: (radius / 3.0).round().max(2.0),
            },
        }
    }

    /// Draw the surface into a window of `size()`.
    pub fn draw(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let size = self.panel_size();
        let tip = self.kind == FlyoutKind::Tip;
        let panel = LogicalRect {
            left: MARGIN,
            top: MARGIN,
            right: MARGIN + size.width,
            bottom: MARGIN + size.height,
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: panel,
                radius: if tip { 8.0 } else { 12.0 },
            },
            BarStyle::Console => Shape::Chamfer {
                bounds: panel,
                cut: if tip { 4.0 } else { 12.0 },
            },
        };
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        match self.style {
            BarStyle::Premium => {
                context.fill_shape(
                    &shape,
                    Fill::VerticalGradient {
                        top: palette.raised_top,
                        bottom: palette.raised_bottom,
                    },
                )?;
                context.outline_shape(&shape, palette.stroke_subtle)?;
                let pixel = context.dpi_scale().device_pixel();
                let lip = LogicalRect {
                    left: panel.left + 12.0,
                    top: panel.top + pixel,
                    right: panel.right - 12.0,
                    bottom: panel.top + pixel * 2.0,
                };
                context.fill_rect(lip, palette.glass_lip)?;
            }
            BarStyle::Console => {
                context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
                context.outline_shape(&shape, palette.stroke_strong)?;
                let brackets = if self.is_held() {
                    palette.accent.with_alpha(0.7)
                } else {
                    palette.stroke_strong
                };
                self.draw_brackets(context, panel, brackets)?;
            }
        }
        for (index, bounds) in self.boxes() {
            self.draw_row(context, palette, index, bounds)?;
        }
        Ok(())
    }

    /// The console's corner brackets, 8 by 8, inset 4.
    fn draw_brackets(
        &self,
        context: &mut RenderContext<'_>,
        panel: LogicalRect,
        color: Color,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let (inset, arm) = (4.0, 8.0);
        let (left, top) = (panel.left + inset, panel.top + inset);
        let (right, bottom) = (panel.right - inset, panel.bottom - inset);
        let arms = [
            (left, top, left + arm, top + pixel),
            (left, top, left + pixel, top + arm),
            (right - arm, bottom - pixel, right, bottom),
            (right - pixel, bottom - arm, right, bottom),
        ];
        for (left, top, right, bottom) in arms {
            context.fill_rect(
                LogicalRect {
                    left,
                    top,
                    right,
                    bottom,
                },
                color,
            )?;
        }
        Ok(())
    }

    fn draw_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let head = LogicalRect {
            bottom: bounds.top + ROW.min(bounds.height()),
            ..bounds
        };
        let marked = self.selected == Some(index);
        let pixel = context.dpi_scale().device_pixel();
        let row = &self.rows[index];
        if let FlyoutRow::NewWindow { .. }
        | FlyoutRow::Action {
            separated: true, ..
        } = row
        {
            let line = LogicalRect {
                top: bounds.top - 4.0,
                bottom: bounds.top - 4.0 + pixel,
                ..bounds
            };
            if !matches!(row, FlyoutRow::Action { .. }) || index > 0 {
                context.fill_rect(line, palette.stroke_subtle)?;
            }
        }
        let card = self.cards.is_some() && matches!(row, FlyoutRow::Window { .. });
        if marked && row.is_selectable() && !card {
            context.fill_shape(&self.plate(head, 6.0), Fill::Solid(palette.surface_control))?;
        }
        let middle = (head.top + head.bottom) / 2.0;
        match row {
            FlyoutRow::Tip { text } => context.draw_text(
                text,
                TextStyle::Caption,
                bounds,
                palette.text_primary,
                TextAlignment::Center,
            ),
            FlyoutRow::Window { .. } if self.cards.is_some() => {
                self.draw_card(context, palette, index, bounds)
            }
            FlyoutRow::Window { .. } => self.draw_window_row(context, palette, index, head),
            FlyoutRow::Heading { .. }
            | FlyoutRow::Name { .. }
            | FlyoutRow::Check { .. }
            | FlyoutRow::Swatches { .. }
            | FlyoutRow::Mode { .. }
            | FlyoutRow::Note { .. }
            | FlyoutRow::Member { .. } => self
                .draw_form_row(context, palette, index, bounds)
                .map(|_| ()),
            FlyoutRow::App { .. } => self.draw_app_row(context, palette, head, row),
            FlyoutRow::NewWindow { .. } => {
                let color = if marked {
                    palette.text_primary
                } else {
                    palette.text_secondary
                };
                let glyph_box = LogicalRect {
                    left: head.left + 8.0,
                    top: middle - 8.0,
                    right: head.left + 24.0,
                    bottom: middle + 8.0,
                };
                context.stroke_glyph(&PLUS, glyph_box, color, self.finish())?;
                let label = LogicalRect {
                    left: head.left + 32.0,
                    ..head
                };
                context.draw_text(
                    "New window",
                    TextStyle::Body,
                    label,
                    color,
                    TextAlignment::Leading,
                )
            }
            FlyoutRow::Action { label, note, .. } => {
                let confirm = self.confirm.as_ref().filter(|confirm| confirm.row == index);
                let text = confirm.map_or(label.as_str(), |confirm| confirm.question.as_str());
                let enabled = note.is_none();
                let label_box = LogicalRect {
                    left: head.left + 12.0,
                    ..head
                };
                context.draw_text(
                    text,
                    if confirm.is_some() {
                        TextStyle::Caption
                    } else {
                        TextStyle::Body
                    },
                    label_box,
                    if enabled {
                        palette.text_primary
                    } else {
                        palette.text_disabled
                    },
                    TextAlignment::Leading,
                )?;
                if let Some(note) = note {
                    let note_box = LogicalRect {
                        left: head.left + 12.0,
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
                    let armed = confirm.arming.is_armed(Instant::now());
                    let critical = if armed {
                        palette.status_critical
                    } else {
                        palette.status_critical.with_alpha(0.5)
                    };
                    let (accept, cancel) = confirm_buttons(bounds);
                    context.outline_shape(&self.plate(accept, 6.0), critical)?;
                    context.draw_text(
                        "Close all",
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
                        "Cancel",
                        TextStyle::Caption,
                        cancel,
                        palette.text_primary,
                        TextAlignment::Center,
                    )?;
                }
                Ok(())
            }
        }
    }
}
