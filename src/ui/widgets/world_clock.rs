//! The world clocks before the clock: each place's time, laid out per
//! placement (the time over the place on a docked bar 40 DIP or more, the
//! place then the time on one line elsewhere, the time over three letters on
//! a slim bar, a row with the offset on a Wide one). One element holds every
//! clock, each in an equal share of it, and its size never follows the name:
//! a name that does not fit its room shows as its first three letters, as on
//! a slim bar, never cut short. The readings are pushed in by the bar, which
//! repaints only when one changes.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{Density, WidgetFrame};
use crate::ui::copy::console_upper;
use crate::ui::widget::Widget;

/// The room kept at each end of a one-line clock, and between its place and
/// its time.
const ONE_LINE_PADDING: f32 = 8.0;
const ONE_LINE_GAP: f32 = 6.0;

/// One place's time as a world clock shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldReading {
    pub place: String,
    /// 24-hour digits.
    pub time: String,
    /// Its offset from the local zone, as a Wide row shows it.
    pub offset: String,
}

pub(in crate::ui) struct WorldClocks {
    readings: Rc<RefCell<Vec<WorldReading>>>,
}

impl WorldClocks {
    pub(in crate::ui) fn new(readings: Rc<RefCell<Vec<WorldReading>>>) -> WorldClocks {
        WorldClocks { readings }
    }
}

/// A place's three letters, as a slim bar and a name too long show it.
fn letters(place: &str) -> String {
    console_upper(place).chars().take(3).collect()
}

/// `place` whole when it fits `room` as `measure` sizes it, else its three
/// letters.
fn place_fitting(place: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(place) <= room { place.to_owned() } else { letters(place) }
}

/// A rect `height` tall, `top` down from `bounds`'s top.
fn band(bounds: LogicalRect, top: f32, height: f32) -> LogicalRect {
    LogicalRect {
        top: bounds.top + top,
        bottom: bounds.top + top + height,
        ..bounds
    }
}

/// A caption's width, as `context` measures it.
fn caption<'a>(context: &'a RenderContext<'_>) -> impl Fn(&str) -> f32 + 'a {
    move |text| context.measure_text(text, TextStyle::Caption).width
}

impl Widget for WorldClocks {
    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let readings = self.readings.borrow();
        if readings.is_empty() {
            return Ok(());
        }
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let vertical = spec.orientation() == crate::ui::bar::Orientation::Vertical;
        let share = if vertical {
            bounds.height() / readings.len() as f32
        } else {
            bounds.width() / readings.len() as f32
        };
        for (index, reading) in readings.iter().enumerate() {
            let offset = share * index as f32;
            let cell = if vertical {
                LogicalRect {
                    top: bounds.top + offset,
                    bottom: bounds.top + offset + share,
                    ..bounds
                }
            } else {
                LogicalRect {
                    left: bounds.left + offset,
                    right: bounds.left + offset + share,
                    ..bounds
                }
            };
            let center = TextAlignment::Center;
            if spec.is_slim() {
                let top = (cell.height() - 32.0) / 2.0;
                let letters = letters(&reading.place);
                context.draw_text(&reading.time, TextStyle::SlimBarValue, band(cell, top, 18.0), palette.text_primary, center)?;
                context.draw_text(&letters, TextStyle::Label, band(cell, top + 18.0, 14.0), palette.text_tertiary, center)?;
                continue;
            }
            if spec.is_wide() {
                let row = LogicalRect {
                    left: cell.left + 8.0,
                    right: cell.right - 8.0,
                    ..cell
                };
                let time_width = context.measure_text(&reading.time, TextStyle::BarValue).width.ceil();
                context.draw_text(&reading.time, TextStyle::BarValue, row, palette.text_primary, TextAlignment::Trailing)?;
                let offset_room = LogicalRect {
                    right: row.right - time_width - 6.0,
                    ..row
                };
                let offset_width = context.measure_text(&reading.offset, TextStyle::Caption).width.ceil();
                context.draw_text(&reading.offset, TextStyle::Caption, offset_room, palette.text_tertiary, TextAlignment::Trailing)?;
                let place_room = LogicalRect {
                    right: offset_room.right - offset_width - 6.0,
                    ..row
                };
                let place = place_fitting(&reading.place, place_room.width(), &caption(context));
                context.draw_text(&place, TextStyle::Caption, place_room, palette.text_primary, TextAlignment::Leading)?;
                continue;
            }
            let two_lines = !spec.is_islands() && spec.density() != Density::Thin;
            if two_lines {
                let top = (cell.height() - 34.0) / 2.0;
                context.draw_text(&reading.time, TextStyle::BarValue, band(cell, top, 18.0), palette.text_primary, center)?;
                let place = LogicalRect {
                    left: cell.left + 4.0,
                    right: cell.right - 4.0,
                    ..band(cell, top + 18.0, 16.0)
                };
                let name = place_fitting(&reading.place, place.width(), &caption(context));
                context.draw_text(&name, TextStyle::Caption, place, palette.text_secondary, center)?;
                continue;
            }
            let time_width = context.measure_text(&reading.time, TextStyle::BarValue).width.ceil();
            let row = band(cell, (cell.height() - 18.0) / 2.0, 18.0);
            let time = LogicalRect {
                left: cell.right - ONE_LINE_PADDING - time_width,
                right: cell.right - ONE_LINE_PADDING + 1.0,
                ..row
            };
            let place = LogicalRect {
                left: cell.left + ONE_LINE_PADDING,
                right: time.left - ONE_LINE_GAP,
                ..row
            };
            let name = place_fitting(&reading.place, place.width(), &caption(context));
            context.draw_text(&name, TextStyle::Caption, place, palette.text_secondary, TextAlignment::Leading)?;
            context.draw_text(&reading.time, TextStyle::BarValue, time, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::place_fitting;

    #[test]
    fn a_name_too_long_for_its_room_shows_as_three_letters_never_cut() {
        let measure = |text: &str| text.chars().count() as f32 * 7.0;
        assert_eq!(place_fitting("Tokyo", 40.0, &measure), "Tokyo");
        assert_eq!(place_fitting("Montreal", 40.0, &measure), "MON");
        assert_eq!(place_fitting("Montr\u{e9}al", 40.0, &measure), "MON");
        assert_eq!(place_fitting("Singapore", 40.0, &measure), "SIN");
    }
}
