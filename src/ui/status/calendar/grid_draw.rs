//! Drawing the month or the year: the weekday initials in the region's order,
//! six rows of days with the other months' days dimmed, the hover plate, the
//! selected day's outline, today as the accent hexagon (console, or the
//! today-hexagon detail) or a disc, a dot under each busy day, and the week
//! numbers in their own column; or the year's twelve months, this month
//! outlined and the month shown before marked.

// -- Crate Imports --
use super::draw::shifted;
use super::geometry::{Geometry, day_plate};
use super::words::{INITIALS, month_name};
use super::{CalendarPanel, Target, View};
use crate::calendar::Weekday;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis,
    TextAlignment, TextStyle,
};
use crate::ui::copy::console_upper;

impl CalendarPanel {
    pub(super) fn draw_grid(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        match self.view {
            View::Month => {
                self.draw_weekdays(context, palette, geometry, origin)?;
                for index in 0..self.days.len() {
                    self.draw_day(context, palette, geometry, origin, index)?;
                }
                if self.feed.week_numbers {
                    for row in 0..6 {
                        let week = self.feed.weeks.week_of(self.days[row * 7]).week.to_string();
                        let rect = shifted(geometry.week_number(row), origin);
                        context.draw_text(&week, TextStyle::Label, rect, palette.text_tertiary, TextAlignment::Center)?;
                    }
                }
                Ok(())
            }
            View::Year(year) => {
                for month in 1..=12u8 {
                    self.draw_month(context, palette, geometry, origin, (year, month))?;
                }
                Ok(())
            }
        }
    }

    fn draw_weekdays(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let first = self.feed.weeks.first_day;
        for column in 0..7 {
            let weekday = Weekday::from_index(i64::from(first.index()) + column as i64);
            let initial = self.catalog.text(INITIALS[usize::from(weekday.index())]);
            let text = match self.style {
                BarStyle::Console => console_upper(initial),
                BarStyle::Premium => initial.to_owned(),
            };
            let rect = shifted(geometry.weekday(column), origin);
            context.draw_text(&text, TextStyle::Label, rect, palette.text_secondary, TextAlignment::Center)?;
        }
        Ok(())
    }

    fn draw_day(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
        index: usize,
    ) -> Result<(), RenderError> {
        let day = self.days[index];
        let cell = shifted(geometry.cell(index), origin);
        let plate = day_plate(cell);
        let target = Target::Day(index);
        let today = day == self.feed.now.today;
        if today {
            let shape = if self.feed.today_hexagon {
                Shape::Hexagon {
                    bounds: LogicalRect {
                        left: cell.left + 4.0,
                        top: cell.top + 4.0,
                        right: cell.left + 40.0,
                        bottom: cell.top + 36.0,
                    },
                    point_depth: 9.0,
                    axis: ShapeAxis::Horizontal,
                }
            } else {
                Shape::RoundedRect {
                    bounds: plate,
                    radius: 16.0,
                }
            };
            let fill = if self.pressed == Some(target) {
                palette.accent_pressed
            } else if self.hovered == Some(target) {
                palette.accent_hover
            } else {
                palette.accent
            };
            context.fill_shape(&shape, Fill::Solid(fill))?;
        } else {
            self.draw_target_plate(context, palette, target, plate)?;
            if day == self.selected {
                context.outline_shape(&self.plate(plate, 6.0), palette.accent)?;
            }
        }
        let in_month = (day.year, day.month) == self.shown;
        let (style, colour) = match (today, in_month) {
            (true, _) => (TextStyle::BodyStrong, palette.on_accent),
            (false, true) => (TextStyle::Body, palette.text_primary),
            (false, false) => (TextStyle::Body, palette.text_disabled),
        };
        let number = LogicalRect {
            top: cell.top + 10.0,
            bottom: cell.top + 30.0,
            ..cell
        };
        context.draw_text(&day.day.to_string(), style, number, colour, TextAlignment::Center)?;
        if self.busy[index] {
            let dot = LogicalRect {
                left: cell.left + 20.5,
                top: cell.top + 32.0,
                right: cell.left + 23.5,
                bottom: cell.top + 35.0,
            };
            let colour = if today { palette.on_accent } else { palette.text_secondary };
            let shape = match self.style {
                BarStyle::Premium => Shape::RoundedRect {
                    bounds: dot,
                    radius: 1.5,
                },
                BarStyle::Console => Shape::Rect(dot),
            };
            context.fill_shape(&shape, Fill::Solid(colour))?;
        }
        self.draw_focus(context, palette, target, plate)
    }

    fn draw_month(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
        (year, month): (i32, u8),
    ) -> Result<(), RenderError> {
        let cell = shifted(geometry.month_cell(month), origin);
        let target = Target::Month(month);
        let now = self.feed.now.today;
        if self.shown == (year, month) && self.hovered != Some(target) && self.pressed != Some(target) {
            context.fill_shape(&self.plate(cell, 6.0), Fill::Solid(palette.surface_control))?;
        }
        self.draw_target_plate(context, palette, target, cell)?;
        if (now.year, now.month) == (year, month) {
            context.outline_shape(&self.plate(cell, 6.0), palette.accent)?;
        }
        let name = month_name(self.catalog, month);
        context.draw_text(name, TextStyle::Body, cell, palette.text_primary, TextAlignment::Center)?;
        self.draw_focus(context, palette, target, cell)
    }
}
