//! The clock: the time and the date in the catalog's forms, laid out per
//! placement (two lines on a docked bar, one line on islands, a stacked column
//! on a slim bar, a heading on a Wide one; a top bar beside a dock puts the
//! date before the time on one line). The reading is pushed in by the
//! bar, which repaints only when a shown line changes: once a minute on
//! premium, once a second on console, which shows seconds. A click opens the
//! calendar; in the ten minutes before an event, when the person asked for
//! it, the date line names the event instead, in the time's colour.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// -- Crate Imports --
use super::clock_text::{ClockReading, clock_lines};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::config::BarModule;
use crate::ui::bar::{Density, Orientation, TOP_CLOCK_ALONE, WidgetFrame};
use crate::ui::widget::{Widget, WidgetAction};

/// The gap between the time and the date on one line.
const ONE_LINE_GAP: f32 = 8.0;
/// The Wide clock's inset from its element's start and top.
const WIDE_INSET: f32 = 8.0;

// #########
// # Clock #
// #########

pub(in crate::ui) struct Clock {
    reading: Rc<Cell<Option<ClockReading>>>,
    /// The event the date line names in its place.
    next_event: Rc<RefCell<Option<String>>>,
}

impl Clock {
    pub(in crate::ui) fn new(
        reading: Rc<Cell<Option<ClockReading>>>,
        next_event: Rc<RefCell<Option<String>>>,
    ) -> Clock {
        Clock {
            reading,
            next_event,
        }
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
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenCalendar
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let mut lines = clock_lines(self.reading.get(), spec, frame.look.catalog);
        let named = self.next_event.borrow().clone().filter(|_| !spec.is_slim());
        let date_colour = if named.is_some() {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        if let Some(event) = named {
            lines.date = event;
        }
        let height = bounds.height();
        let center = TextAlignment::Center;
        let (time_shown, date_shown) = (spec.shows(BarModule::Clock), spec.shows(BarModule::Date));
        if !date_shown {
            lines.date.clear();
            lines.extra = None;
        }
        if !time_shown {
            lines.time.clear();
        }
        // The time or the date alone sits centred in the element; a Wide
        // clock keeps its heading layout and leaves the other line out.
        if time_shown != date_shown && !spec.is_wide() {
            let (text, style, colour) = match (time_shown, spec.is_slim()) {
                (true, true) => (&lines.time, TextStyle::SlimBarValue, palette.text_primary),
                (true, false) => (&lines.time, TextStyle::BarValue, palette.text_primary),
                (false, true) => (&lines.date, TextStyle::Label, palette.text_secondary),
                (false, false) => (&lines.date, TextStyle::Caption, date_colour),
            };
            return context.draw_text(text, style, bounds, colour, center);
        }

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
                date_colour,
                leading,
            );
        }

        if spec.is_top_bar() {
            // One line against the bar's end, the date before the time.
            let row = line(bounds, (height - 18.0) / 2.0, 18.0);
            let time_width = context.measure_text(&lines.time, TextStyle::BarValue).width;
            let time_left = bounds.right - ONE_LINE_GAP - time_width - 1.0;
            let time_rect = LogicalRect { left: time_left, right: bounds.right - ONE_LINE_GAP, ..row };
            let date_rect = LogicalRect { left: bounds.left, right: time_left - ONE_LINE_GAP, ..row };
            // A clock short of room shows its time alone.
            if bounds.width() > TOP_CLOCK_ALONE {
                context.draw_text(&lines.date, TextStyle::Caption, date_rect, date_colour, TextAlignment::Trailing)?;
            }
            return context.draw_text(
                &lines.time,
                TextStyle::BarValue,
                time_rect,
                palette.text_primary,
                TextAlignment::Trailing,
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
                date_colour,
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
                    date_colour,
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
    use super::super::clock_text::{ClockReading, clock_lines};
    use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
    use crate::locale::Catalog;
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
            part: crate::config::BarPart::Whole,
            edge,
            form: BarForm::Docked,
            aesthetic,
            thickness: 48.0,
            vertical_width: width,
            details: Details::NONE,
            clock_seconds: false,
            lineup: crate::config::BarLineup::home(crate::config::BarModules::of(&crate::config::BarModule::ALL)),
            media_titles: true,
            status_icons: crate::config::StatusIcons::ALL,
            alignment: crate::config::BarAlignment::Left,
            media_place: crate::config::MediaPlace::BarEnd,
            centred_media_place: crate::config::CentredMediaPlace::Left,
            start_search: crate::config::StartButtonSearch::WhenRoom,
            show_desktop: true,
            reserved_middle: false,
            language_pair: false,
        }
    }

    fn shown(
        edge: DockEdge,
        aesthetic: BarStyle,
        width: BarWidth,
    ) -> (String, String, Option<String>) {
        let lines = clock_lines(
            Some(READING),
            &spec(edge, aesthetic, width),
            Catalog::english(),
        );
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
        let english = Catalog::english();
        assert_eq!(
            clock_lines(Some(READING), &premium, english),
            clock_lines(Some(later), &premium, english)
        );
        assert_ne!(
            clock_lines(Some(READING), &console, english),
            clock_lines(Some(later), &console, english)
        );
        assert_eq!(clock_lines(None, &premium, english).time, "--:--");
    }

    #[test]
    fn french_writes_its_own_names_the_first_and_its_numeric_date() {
        let french = Catalog::bundled("fr").expect("bundled");
        let first_of_august = ClockReading {
            day: 1,
            month: 8,
            day_of_week: 6,
            ..READING
        };
        let shown = |edge, aesthetic, width| {
            let lines = clock_lines(Some(first_of_august), &spec(edge, aesthetic, width), french);
            (lines.date, lines.extra)
        };
        let slim = BarWidth::Slim;
        assert_eq!(
            shown(DockEdge::Bottom, BarStyle::Premium, slim),
            ("sam. 1er ao\u{fb}t".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Left, BarStyle::Premium, BarWidth::Wide),
            ("samedi 1er ao\u{fb}t".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Bottom, BarStyle::Console, slim),
            ("SAM 01/08".into(), None)
        );
        assert_eq!(
            shown(DockEdge::Right, BarStyle::Console, slim),
            ("SAM".into(), Some("01/08".into()))
        );
    }
}
