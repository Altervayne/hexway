//! Drawing one agenda row: its rail (the accent for the event under way),
//! its start, or "All day" at its end, its title trimmed before its pill, the
//! hover plate, and an opened event's details in place under it.

// -- Crate Imports --
use super::rows::{DETAIL_LINE, EventRow, Tone};
use super::words::ALL_DAY;
use super::geometry::ROW;
use super::{CalendarPanel, Target};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

impl CalendarPanel {
    pub(super) fn draw_event(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        event: &EventRow,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let target = Target::Event(index);
        let head = LogicalRect {
            bottom: bounds.top + ROW,
            ..bounds
        };
        let plate = LogicalRect {
            left: head.left - 6.0,
            right: head.right + 6.0,
            top: head.top + 2.0,
            bottom: head.bottom - 2.0,
        };
        self.draw_target_plate(context, palette, target, plate)?;
        let details = palette.text_secondary;
        let palette = self.frame.plate_palette(palette, self.hovered == Some(target) || self.pressed == Some(target));
        let past = event.tone == Tone::Past;
        let rail_colour = match event.tone {
            Tone::UnderWay => palette.accent,
            Tone::Upcoming => palette.stroke_strong,
            Tone::Past => palette.stroke_subtle,
        };
        let rail = LogicalRect {
            left: head.left,
            top: head.top + 8.0,
            right: head.left + 3.0,
            bottom: head.top + 32.0,
        };
        let rail_shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: rail,
                radius: 1.5,
            },
            BarStyle::Console => Shape::Rect(rail),
        };
        context.fill_shape(&rail_shape, Fill::Solid(rail_colour))?;
        let (title_colour, time_colour) = if past {
            (palette.text_tertiary, palette.text_tertiary)
        } else {
            (palette.text_primary, palette.text_secondary)
        };
        let mut title = LogicalRect {
            left: head.left + 66.0,
            ..head
        };
        match &event.time {
            Some(time) => {
                let time_box = LogicalRect {
                    left: head.left + 14.0,
                    right: head.left + 54.0,
                    ..head
                };
                context.draw_text(time, TextStyle::Caption, time_box, time_colour, TextAlignment::Leading)?;
            }
            None => {
                title.left = head.left + 14.0;
                let tag = self.catalog.text(ALL_DAY);
                let width = context.measure_text(tag, TextStyle::Caption).width;
                context.draw_text(tag, TextStyle::Caption, head, palette.text_tertiary, TextAlignment::Trailing)?;
                title.right -= width + 8.0;
            }
        }
        if let Some(pill) = &event.pill {
            let width = context.measure_text(pill, TextStyle::Caption).width.ceil() + 16.0;
            let middle = (head.top + head.bottom) / 2.0;
            let bounds = LogicalRect {
                left: head.right - width,
                top: middle - 10.0,
                right: head.right,
                bottom: middle + 10.0,
            };
            let shape = match self.style {
                BarStyle::Premium => Shape::RoundedRect { bounds, radius: 10.0 },
                BarStyle::Console => Shape::Chamfer { bounds, cut: 3.0 },
            };
            context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
            context.draw_text(pill, TextStyle::Caption, bounds, palette.text_primary, TextAlignment::Center)?;
            title.right = bounds.left - 8.0;
        }
        context.draw_text(&event.title, TextStyle::Body, title, title_colour, TextAlignment::Leading)?;
        if self.open == Some(index) {
            self.draw_details(context, details, head)?;
        }
        self.draw_focus(context, palette, target, plate)
    }

    fn draw_details(
        &self,
        context: &mut RenderContext<'_>,
        colour: Color,
        head: LogicalRect,
    ) -> Result<(), RenderError> {
        for (line_index, text) in self.detail_lines.iter().enumerate() {
            let top = head.bottom + line_index as f32 * DETAIL_LINE;
            let line = LogicalRect {
                left: head.left + 14.0,
                top,
                bottom: top + DETAIL_LINE,
                ..head
            };
            context.draw_text(text, TextStyle::Caption, line, colour, TextAlignment::Leading)?;
        }
        Ok(())
    }
}
