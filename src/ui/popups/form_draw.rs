//! Drawing the hive forms' rows and the hive card's: a panel's heading with
//! what it says beside it, the name field and the windows to tick (drawn in
//! `form_field_draw`), the object colours as flat-top hexagons with a ring
//! on the chosen one, the mode as two segments, a quiet line, and a hive's
//! member with whether it is open.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::form_input::{mode_halves, more_box, swatch_boxes};
use super::rows::FlyoutRow;
use crate::render::theme::{Palette, label_colour_on, object_colour};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::copy::{FEWER_COLOURS, MODE_ON_TOP, MODE_ONLY_THIS, MORE_COLOURS};

impl WindowFlyout {
    /// A form row in its box. Returns false for a row of another kind.
    pub(super) fn draw_form_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        let marked = self.selected == Some(index);
        match &self.rows[index] {
            FlyoutRow::Heading { text, detail } => {
                let width = context
                    .measure_text(detail, TextStyle::Caption)
                    .width
                    .ceil();
                let detail_box = LogicalRect {
                    left: bounds.right - 8.0 - width,
                    right: bounds.right - 8.0,
                    ..bounds
                };
                context.draw_text(
                    detail,
                    TextStyle::Caption,
                    detail_box,
                    palette.text_secondary,
                    TextAlignment::Leading,
                )?;
                context.draw_text(
                    text,
                    TextStyle::BodyStrong,
                    LogicalRect {
                        left: bounds.left + 8.0,
                        right: detail_box.left - 8.0,
                        ..bounds
                    },
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
            }
            FlyoutRow::Name { text, fresh } => {
                self.draw_name_field(context, palette, bounds, text, *fresh)?
            }
            FlyoutRow::Check { .. } => self.draw_check_row(context, palette, index, bounds)?,
            FlyoutRow::Swatches {
                colors,
                chosen,
                more,
            } => {
                if let Some(cell) = more_box(bounds, colors.len(), *more) {
                    let words = if *more == Some(true) { FEWER_COLOURS } else { MORE_COLOURS };
                    context.draw_text(
                        self.catalog.text(words),
                        TextStyle::Caption,
                        cell,
                        palette.text_secondary,
                        TextAlignment::Leading,
                    )?;
                }
                for (at, (swatch, name)) in swatch_boxes(bounds, colors.len(), *more)
                    .into_iter()
                    .zip(colors)
                    .enumerate()
                {
                    let hexagon = Shape::Hexagon {
                        bounds: swatch,
                        point_depth: 6.0,
                        axis: ShapeAxis::Horizontal,
                    };
                    let fill = object_colour(name).unwrap_or(palette.surface_control);
                    context.fill_shape(&hexagon, Fill::Solid(fill))?;
                    if *chosen == Some(at) {
                        let ring = LogicalRect {
                            left: swatch.left - 3.0,
                            top: swatch.top - 3.0,
                            right: swatch.right + 3.0,
                            bottom: swatch.bottom + 3.0,
                        };
                        context.stroke_shape(
                            &Shape::RoundedRect {
                                bounds: ring,
                                radius: 4.0,
                            },
                            2.0,
                            label_colour_on(fill, palette).unwrap_or(palette.text_primary),
                        )?;
                    }
                }
            }
            FlyoutRow::Mode { only_this } => {
                let (left, right) = mode_halves(bounds);
                let frame = self.plate(
                    LogicalRect {
                        right: right.right,
                        ..left
                    },
                    6.0,
                );
                context.outline_shape(&frame, palette.stroke_subtle)?;
                for (half, label, on) in [
                    (left, self.catalog.text(MODE_ONLY_THIS), *only_this),
                    (right, self.catalog.text(MODE_ON_TOP), !*only_this),
                ] {
                    if on {
                        context.fill_shape(
                            &self.plate(half, 6.0),
                            Fill::Solid(palette.surface_pressed),
                        )?;
                    }
                    let ink = if on {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    };
                    context.draw_text(
                        label,
                        TextStyle::Caption,
                        half,
                        ink,
                        TextAlignment::Center,
                    )?;
                }
                if marked {
                    context.outline_shape(&frame, palette.accent)?;
                }
            }
            FlyoutRow::Note { text } => {
                context.draw_text(
                    text,
                    TextStyle::Caption,
                    LogicalRect {
                        left: bounds.left + 8.0,
                        ..bounds
                    },
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
            FlyoutRow::Member {
                icon,
                initial,
                title,
                open,
                note,
            } => {
                self.draw_icon(context, palette, &[icon.as_ref()], *initial, bounds, 16.0)?;
                let mut right = bounds.right - 8.0;
                if let Some(note) = note {
                    let width = context.measure_text(note, TextStyle::Caption).width.ceil();
                    let note_box = LogicalRect {
                        left: (right - width).max(bounds.left + 40.0),
                        right,
                        ..bounds
                    };
                    context.draw_text(
                        note,
                        TextStyle::Caption,
                        note_box,
                        palette.text_tertiary,
                        TextAlignment::Leading,
                    )?;
                    right = note_box.left - 8.0;
                }
                let ink = if *open {
                    palette.text_primary
                } else {
                    palette.text_tertiary
                };
                context.draw_text(
                    title,
                    TextStyle::Caption,
                    LogicalRect {
                        left: bounds.left + 36.0,
                        right: right.max(bounds.left + 36.0),
                        ..bounds
                    },
                    ink,
                    TextAlignment::Leading,
                )?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
