//! The calendar panel's state: the month on six rows on every week start,
//! a selection that survives a new feed, the header's way back to today,
//! the year view and the wheel, the agenda's pills and its last lines, the
//! keys, and a size that never changes between months.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::feed::{AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow};
use crate::ui::status::panel_input::{PanelKey, PanelPointer};
use super::{CalendarPanel, Target, View};
use crate::calendar::{CivilDate, FirstWeek, MergedAgenda, WeekRule, Weekday, Window};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::LogicalPoint;

pub(super) fn date(month: u8, day: u8) -> CivilDate {
    CivilDate::new(2026, month, day).expect("a date")
}

/// A feed on 5 October 2026 at `hour`:`minute`, weeks from `first_day`.
pub(super) fn feed(hour: u32, minute: u32, first_day: Weekday, agenda: AgendaFeed) -> CalendarFeed {
    CalendarFeed {
        now: CalendarNow {
            today: date(10, 5),
            second: hour * 3600 + minute * 60,
        },
        weeks: WeekRule {
            first_day,
            first_week: FirstWeek::FirstFourDayWeek,
        },
        week_numbers: false,
        today_hexagon: false,
        seconds: false,
        agenda,
        world: Vec::new(),
    }
}

/// The events of `ics` over `window`, through the reader, the local zone at
/// UTC.
pub(super) fn read_over(ics: &[u8], window: Window) -> MergedAgenda {
    use crate::calendar::{CalendarFile, Fetched, FileIdentity, FixedOffset, Stopwatch, ZoneProvider, ZoneRules};
    struct Utc;
    impl ZoneProvider for Utc {
        fn resolve(&self, _id: &str) -> Option<Box<dyn ZoneRules>> {
            None
        }
        fn local(&self) -> Box<dyn ZoneRules> {
            Box::new(FixedOffset(0))
        }
    }
    let mut file = CalendarFile::default();
    let mut answers = vec![Fetched::Bytes(ics.to_vec(), FileIdentity { size: 1, modified: None })].into_iter();
    let stopwatch = || -> Box<dyn Stopwatch> { Box::new(std::time::Instant::now()) };
    file.refresh(&mut || answers.next().unwrap_or(Fetched::Missing), &|_| {}, &Utc, window, &stopwatch);
    MergedAgenda::merge(&[file.agenda.as_ref().expect("read")])
}

/// The agenda of `ics` read around 5 October 2026, from one ready file.
pub(super) fn agenda_of(ics: &[u8]) -> AgendaFeed {
    let window = Window::around(date(10, 5)).expect("a window");
    AgendaFeed::Files {
        merged: Rc::new(read_over(ics, window)),
        covers: Some(window),
        browse: None,
        files: vec![AgendaFile {
            name: "events.ics".to_owned(),
            state: AgendaFileState::Ready,
            updated: Some(date(10, 3)),
        }],
    }
}

/// The little calendar file most tests read.
pub(super) const ICS: &[u8] = b"BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261005\r\nDTEND;VALUE=DATE:20261006\r\nSUMMARY:Release week\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T093000\r\nDTEND:20261005T094500\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:review\r\nDTSTART:20261005T110000\r\nDTEND:20261005T120000\r\nSUMMARY:Design review\r\nLOCATION:Room 3\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261013T093000\r\nDTEND:20261013T094500\r\nSUMMARY:Planning\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

/// An agenda read from a little calendar file, through the reader.
fn agenda() -> AgendaFeed {
    agenda_of(ICS)
}

pub(super) fn panel(feed: CalendarFeed) -> CalendarPanel {
    let mut panel = CalendarPanel::new(feed, Catalog::english(), BarStyle::Premium);
    panel.fit_text(&|text, _| text.len() as f32 * 7.0);
    panel
}

pub(super) fn titles(panel: &CalendarPanel) -> Vec<String> {
    panel.day_rows.events.iter().map(|row| row.title.clone()).collect()
}

#[test]
fn the_month_starts_on_the_regions_first_day_and_keeps_six_rows() {
    let monday = panel(feed(10, 0, Weekday::Monday, AgendaFeed::NoFile));
    assert_eq!(monday.days[0], date(9, 28));
    assert_eq!(monday.days[41], date(11, 8));
    let sunday = panel(feed(10, 0, Weekday::Sunday, AgendaFeed::NoFile));
    assert_eq!(sunday.days[0], date(9, 27));
    let size = sunday.size();
    let mut later = sunday;
    later.on_key(PanelKey::PageDown);
    later.on_key(PanelKey::PageDown);
    assert_eq!(later.shown, (2026, 12));
    assert_eq!(later.size(), size, "a month never resizes the panel");
}

#[test]
fn todays_agenda_puts_all_day_events_first_with_now_and_soon_pills() {
    let mut at_nine_twenty = panel(feed(9, 20, Weekday::Monday, agenda()));
    assert_eq!(titles(&at_nine_twenty), ["Release week", "Standup", "Design review"]);
    let pills: Vec<Option<String>> = at_nine_twenty.day_rows.events.iter().map(|row| row.pill.clone()).collect();
    assert_eq!(pills, [None, Some("in 10 min".to_owned()), None]);
    at_nine_twenty.set_feed(feed(11, 20, Weekday::Monday, agenda()));
    let pills: Vec<Option<String>> = at_nine_twenty.day_rows.events.iter().map(|row| row.pill.clone()).collect();
    assert_eq!(pills, [None, None, Some("Now".to_owned())]);
    let evening = panel(feed(18, 0, Weekday::Monday, agenda()));
    let (closing, next) = evening.day_rows.closing_lines(Catalog::english()).expect("nothing else today");
    assert_eq!(closing, "Nothing else today");
    assert_eq!(next.as_deref(), Some("Next: Tue 13 Oct, 09:30 Planning"));
}

#[test]
fn a_chosen_day_survives_a_new_feed_and_the_header_goes_back_to_today() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda()));
    panel.on_key(PanelKey::Right);
    assert_eq!(panel.selected, date(10, 6));
    assert!(titles(&panel).is_empty());
    assert_eq!(panel.day_rows.empty_line(Catalog::english()).as_deref(), Some("No events"));
    panel.set_feed(feed(10, 1, Weekday::Monday, agenda()));
    assert_eq!(panel.selected, date(10, 6), "a minute's tick moves nothing");
    for _ in 0..5 {
        panel.on_key(PanelKey::Down);
    }
    assert_eq!(panel.shown, (2026, 11), "crossing into November turns the grid");
    panel.on_key(PanelKey::Home);
    assert_eq!((panel.selected, panel.shown), (date(10, 5), (2026, 10)));
    assert!(panel.on_key(PanelKey::Escape).dismiss);
}

#[test]
fn the_title_opens_the_year_and_a_month_picks_it() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, AgendaFeed::NoFile));
    panel.focus = Target::Title;
    panel.on_key(PanelKey::Enter);
    assert_eq!(panel.view, View::Year(2026));
    panel.on_key(PanelKey::PageDown);
    assert_eq!(panel.view, View::Year(2027));
    panel.focus = Target::Month(3);
    panel.on_key(PanelKey::Space);
    assert_eq!((panel.view, panel.shown), (View::Month, (2027, 3)));
}

#[test]
fn the_wheel_turns_months_over_the_grid_and_the_link_asks_for_settings() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, AgendaFeed::NoFile));
    let geometry = panel.geometry();
    let rect = panel.frame.panel_rect(crate::render::LogicalSize {
        width: geometry.width,
        height: geometry.height,
    });
    let cell = geometry.cell(10);
    let over_grid = LogicalPoint {
        x: rect.left + cell.left + 20.0,
        y: rect.top + cell.top + 20.0,
    };
    panel.on_pointer(PanelPointer::Wheel {
        position: over_grid,
        delta: -60,
    });
    assert_eq!(panel.shown, (2026, 10), "half a notch waits for the rest");
    panel.on_pointer(PanelPointer::Wheel {
        position: over_grid,
        delta: -60,
    });
    assert_eq!(panel.shown, (2026, 11));
    let foot = LogicalPoint {
        x: rect.left + geometry.foot.left + 10.0,
        y: rect.top + geometry.foot.top + 10.0,
    };
    panel.on_pointer(PanelPointer::Pressed(foot));
    let clicked = panel.on_pointer(PanelPointer::Released(foot));
    assert_eq!(clicked.action, Some(crate::ui::PanelAction::OpenCalendarSettings));
    assert!(clicked.dismiss);
}

#[test]
fn an_opened_event_shows_its_time_and_place_in_place() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda()));
    panel.focus = Target::Event(2);
    panel.on_key(PanelKey::Enter);
    panel.fit_text(&|text, _| text.len() as f32 * 7.0);
    assert_eq!(panel.open, Some(2));
    assert_eq!(panel.detail_lines.first().map(String::as_str), Some("11:00 - 12:00, Room 3"));
    panel.on_key(PanelKey::Enter);
    assert_eq!(panel.open, None);
}

/// A calendar on a day with events, one of them under way, or on its year.
pub(in crate::ui::status) fn sample_calendar(year: bool) -> CalendarPanel {
    let mut feed = feed(11, 20, Weekday::Monday, agenda());
    (feed.week_numbers, feed.seconds) = (true, true);
    let mut panel = panel(feed);
    if year {
        panel.view = View::Year(2026);
    }
    panel
}
