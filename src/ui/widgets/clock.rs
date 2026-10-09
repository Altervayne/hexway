//! The clock: the time and the date in fixed English forms, laid out per
//! placement (two lines on a docked bar, one line on islands, a stacked column
//! on a slim bar, a heading on a Wide one). The reading is pushed in by the
//! bar, which repaints only when a shown line changes: once a minute on
//! premium, once a second on console, which shows seconds.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{BarSpec, Density, Orientation, WidgetFrame};
use crate::ui::widget::Widget;

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The gap between the time and the date on one line.
const ONE_LINE_GAP: f32 = 8.0;
/// The Wide clock's inset from its element's start and top.
const WIDE_INSET: f32 = 8.0;

// #################
// # Clock reading #
// #################

/// The local wall-clock time and date, as the bar receives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockReading {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub day: u8,
    /// 1 for January.
    pub month: u8,
    /// 0 for Sunday.
    pub day_of_week: u8,
}

/// The lines a clock shows. `extra` is the slim column's third line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ClockLines {
    pub(in crate::ui) time: String,
    pub(in crate::ui) date: String,
    pub(in crate::ui) extra: Option<String>,
}

/// The first three letters of a name.
fn short(name: &str) -> &str {
    &name[..3]
}

/// What a clock on this bar shows for `reading`, or the empty form before the
/// first reading.
pub(in crate::ui) fn clock_lines(reading: Option<ClockReading>, spec: &BarSpec) -> ClockLines {
    let Some(reading) = reading else {
        return ClockLines {
            time: "--:--".to_owned(),
            date: String::new(),
            extra: None,
        };
    };
    let console = spec.is_console();
    let weekday = WEEKDAYS[usize::from(reading.day_of_week % 7)];
    let month = MONTHS[usize::from(reading.month.clamp(1, 12) - 1)];
    let short_weekday = if console {
        short(weekday).to_uppercase()
    } else {
        short(weekday).to_owned()
    };
    let numeric_date = format!("{:02}.{:02}", reading.day, reading.month);
    let minutes = format!("{:02}:{:02}", reading.hour, reading.minute);
    let with_seconds = format!("{minutes}:{:02}", reading.second);

    if spec.is_slim() {
        return ClockLines {
            time: minutes,
            date: short_weekday,
            extra: Some(numeric_date),
        };
    }
    let time = if spec.shows_seconds() {
        with_seconds
    } else {
        minutes
    };
    let date = match (console, spec.is_wide()) {
        (true, _) => format!("{short_weekday} {numeric_date}"),
        (false, true) => format!("{weekday} {} {month}", reading.day),
        (false, false) => format!("{short_weekday} {} {}", reading.day, short(month)),
    };
    ClockLines {
        time,
        date,
        extra: None,
    }
}

// #########
// # Clock #
// #########

pub(in crate::ui) struct Clock {
    reading: Rc<Cell<Option<ClockReading>>>,
}

impl Clock {
    pub(in crate::ui) fn new(reading: Rc<Cell<Option<ClockReading>>>) -> Clock {
        Clock { reading }
    }
}

/// A rect one line box tall, `top` down from `bounds`'s top.
fn line(bounds: LogicalRect, top: f32, height: f32) -> LogicalRect {
    LogicalRect {
        top: bounds.top + top,
        bottom: bounds.top + top + height,
        ..bounds
    }
}

impl Widget for Clock {
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let lines = clock_lines(self.reading.get(), spec);
        let height = bounds.height();
        let center = TextAlignment::Center;

        if spec.orientation() == Orientation::Vertical {
            if spec.is_slim() {
                // 18 + 14 + 14, centred in the element.
                let top = (height - 46.0) / 2.0;
                let extra = lines.extra.as_deref().unwrap_or_default();
                context.draw_text(
                    &lines.time,
                    TextStyle::SlimBarValue,
                    line(bounds, top, 18.0),
                    palette.text_primary,
                    center,
                )?;
                context.draw_text(
                    &lines.date,
                    TextStyle::Label,
                    line(bounds, top + 18.0, 14.0),
                    palette.text_secondary,
                    center,
                )?;
                return context.draw_text(
                    extra,
                    TextStyle::Label,
                    line(bounds, top + 32.0, 14.0),
                    palette.text_tertiary,
                    center,
                );
            }
            let (date_style, date_height) = if spec.is_console() {
                (TextStyle::Label, 14.0)
            } else {
                (TextStyle::Caption, 16.0)
            };
            // The Wide clock hangs from its top, 8 in, like the rest of the column.
            let top = WIDE_INSET;
            let inset = LogicalRect {
                left: bounds.left + WIDE_INSET,
                right: bounds.right - WIDE_INSET,
                ..bounds
            };
            let leading = TextAlignment::Leading;
            context.draw_text(
                &lines.time,
                TextStyle::Heading,
                line(inset, top, 28.0),
                palette.text_primary,
                leading,
            )?;
            return context.draw_text(
                &lines.date,
                date_style,
                line(inset, top + 28.0, date_height),
                palette.text_secondary,
                leading,
            );
        }

        if spec.is_islands() {
            // One line: the time and the date centred together as a group.
            let time_width = context.measure_text(&lines.time, TextStyle::BarValue).width;
            let date_width = context.measure_text(&lines.date, TextStyle::Caption).width;
            let group = time_width + ONE_LINE_GAP + date_width;
            let left = bounds.left + ((bounds.width() - group) / 2.0).max(0.0);
            let row = line(bounds, (height - 18.0) / 2.0, 18.0);
            let time_rect = LogicalRect {
                left,
                right: (left + time_width + 1.0).min(bounds.right),
                ..row
            };
            let date_rect = LogicalRect {
                left: left + time_width + ONE_LINE_GAP,
                right: bounds.right,
                ..row
            };
            context.draw_text(
                &lines.time,
                TextStyle::BarValue,
                time_rect,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            return context.draw_text(
                &lines.date,
                TextStyle::Caption,
                date_rect,
                palette.text_secondary,
                TextAlignment::Leading,
            );
        }

        match spec.density() {
            Density::Thin => context.draw_text(
                &lines.time,
                TextStyle::BarValue,
                bounds,
                palette.text_primary,
                center,
            ),
            density => {
                let time_height = if density == Density::Comfortable {
                    18.0
                } else {
                    16.0
                };
                let top = (height - time_height - 16.0) / 2.0;
                context.draw_text(
                    &lines.time,
                    TextStyle::BarValue,
                    line(bounds, top, time_height),
                    palette.text_primary,
                    center,
                )?;
                context.draw_text(
                    &lines.date,
                    TextStyle::Caption,
                    line(bounds, top + time_height, 16.0),
                    palette.text_secondary,
                    center,
                )
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClockReading, clock_lines};
    use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
    use crate::ui::bar::BarSpec;

    const READING: ClockReading = ClockReading {
        hour: 10,
        minute: 52,
        second: 7,
        day: 5,
        month: 10,
        day_of_week: 1,
    };

    fn spec(edge: DockEdge, aesthetic: BarStyle, width: BarWidth) -> BarSpec {
        BarSpec {
            edge,
            form: BarForm::Docked,
            aesthetic,
            thickness: 48.0,
            vertical_width: width,
            details: Details::NONE,
            clock_seconds: false,
        }
    }

    fn shown(
        edge: DockEdge,
        aesthetic: BarStyle,
        width: BarWidth,
    ) -> (String, String, Option<String>) {
        let lines = clock_lines(Some(READING), &spec(edge, aesthetic, width));
        (lines.time, lines.date, lines.extra)
    }

    #[test]
    fn each_placement_shows_its_fixed_english_form() {
        let slim = BarWidth::Slim;
        assert_eq!(
            shown(DockEdge::Bottom, BarStyle::Premium, slim),
            ("10:52".into(), "Mon 5 Oct".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Top, BarStyle::Console, slim),
            ("10:52:07".into(), "MON 05.10".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Left, BarStyle::Premium, slim),
            ("10:52".into(), "Mon".into(), Some("05.10".into()))
        );
        assert_eq!(
            shown(DockEdge::Right, BarStyle::Console, slim),
            ("10:52".into(), "MON".into(), Some("05.10".into()))
        );
        assert_eq!(
            shown(DockEdge::Left, BarStyle::Premium, BarWidth::Wide),
            ("10:52".into(), "Monday 5 October".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Left, BarStyle::Console, BarWidth::Wide),
            ("10:52:07".into(), "MON 05.10".into(), None)
        );
    }

    #[test]
    fn premium_changes_only_with_the_minute_and_console_with_the_second() {
        let premium = spec(DockEdge::Bottom, BarStyle::Premium, BarWidth::Slim);
        let console = spec(DockEdge::Bottom, BarStyle::Console, BarWidth::Slim);
        let later = ClockReading {
            second: 8,
            ..READING
        };
        assert_eq!(
            clock_lines(Some(READING), &premium),
            clock_lines(Some(later), &premium)
        );
        assert_ne!(
            clock_lines(Some(READING), &console),
            clock_lines(Some(later), &console)
        );
        assert_eq!(clock_lines(None, &premium).time, "--:--");
    }
}
