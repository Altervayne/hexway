//! The calendar panel past its first look: titles and places on one line and
//! descriptions wrapped by paragraph, an event without a title, a month
//! browsed past what was read (loading, never "No events", until its range
//! comes), an opened event found again after a fresh read, and the years'
//! bounds, where the arrows stop and the title stays the grid's.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::calendar_tests::{ICS, agenda_of, date, feed, panel, read_over, titles};
use super::feed::AgendaFeed;
use crate::ui::status::panel_input::PanelKey;
use super::{Target, View};
use crate::calendar::{CivilDate, Weekday, Window};
use crate::locale::Catalog;

const BROKEN_LINES: &[u8] = b"BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T110000\r\nDTEND:20261005T120000\r\nSUMMARY:Design\\nreview\r\n\
LOCATION:Room 3\\nFloor 2\r\nDESCRIPTION:Agenda:\\n____________________\\n\\nOne\\n- - - -\\nTwo\\nThree\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T130000\r\nDTEND:20261005T140000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261013T093000\r\nDTEND:20261013T094500\r\nSUMMARY:Planning\\nday\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

#[test]
fn titles_and_places_keep_to_one_line_and_a_description_wraps_by_paragraph() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda_of(BROKEN_LINES)));
    assert_eq!(titles(&panel), ["Design review", "(No title)"]);
    panel.focus = Target::Event(0);
    panel.on_key(PanelKey::Enter);
    panel.fit_text(&|text, _| text.len() as f32 * 7.0);
    assert_eq!(panel.detail_lines, ["11:00 - 12:00, Room 3 Floor 2", "Agenda:", "One", "Two"]);
    let evening = super::calendar_tests::panel(feed(18, 0, Weekday::Monday, agenda_of(BROKEN_LINES)));
    let (_, next) = evening.day_rows.closing_lines(Catalog::english()).expect("nothing else today");
    assert_eq!(next.as_deref(), Some("Next: Tue 13 Oct, 09:30 Planning day"));
}

/// A weekly meeting, read past the usual window too.
const WEEKLY: &[u8] = b"BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T093000\r\nDTEND:20261005T094500\r\nSUMMARY:Standup\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

#[test]
fn a_day_past_what_was_read_loads_until_its_range_comes() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda_of(WEEKLY)));
    assert_eq!(panel.wanted_range(), None, "the usual window covers October");
    for _ in 0..70 {
        panel.on_key(PanelKey::Down);
    }
    let far = panel.selected;
    assert!(panel.days[0] > date(10, 5).add_days(400).expect("a day"), "{far:?}: the whole grid past the window");
    assert!(panel.day_rows.pending);
    assert_eq!(panel.day_rows.empty_line(Catalog::english()), None, "never a silent No events");
    let range = panel.wanted_range().expect("a range to read");
    assert!(range.contains(far) && range.contains(panel.days[0]) && range.contains(panel.days[41]));
    assert!(range.first < panel.days[0] && range.last > panel.days[41], "it reaches past the grid");
    let AgendaFeed::Files { merged, covers, files, .. } = agenda_of(WEEKLY) else {
        unreachable!("a file is set");
    };
    let browsed = AgendaFeed::Files {
        merged,
        covers,
        browse: Some((range, Rc::new(read_over(WEEKLY, range)))),
        files,
    };
    panel.set_feed(feed(10, 1, Weekday::Monday, browsed));
    assert!(!panel.day_rows.pending);
    assert_eq!(panel.wanted_range(), Some(range), "held: no new read");
    assert!(panel.busy.iter().any(|busy| *busy), "the browsed month has its dots");
    let monday = panel.days.iter().position(|day| day.weekday() == Weekday::Monday && day.month == far.month);
    assert!(monday.is_some_and(|index| panel.busy[index]), "the dots come from the browsed range");
    panel.on_key(PanelKey::PageDown);
    assert_eq!(panel.wanted_range(), Some(range), "the next month over is in the range held");
}

#[test]
fn an_opened_event_is_found_again_after_a_fresh_read_or_closed_when_gone() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda_of(ICS)));
    panel.focus = Target::Event(2);
    panel.on_key(PanelKey::Enter);
    assert_eq!(panel.open, Some(2));
    let earlier = std::str::from_utf8(ICS).expect("text").replace(
        "END:VCALENDAR",
        "BEGIN:VEVENT\r\nDTSTART:20261005T080000\r\nSUMMARY:Coffee\r\nEND:VEVENT\r\nEND:VCALENDAR",
    );
    panel.set_feed(feed(10, 1, Weekday::Monday, agenda_of(earlier.as_bytes())));
    assert_eq!(panel.open, Some(3), "the same event, one row down");
    assert_eq!(titles(&panel)[3], "Design review");
    let gone = std::str::from_utf8(ICS).expect("text").replace("UID:review", "UID:other");
    panel.set_feed(feed(10, 2, Weekday::Monday, agenda_of(gone.as_bytes())));
    assert_eq!(panel.open, None, "another event in its place is not opened");
}

#[test]
fn the_year_and_the_month_stop_at_the_years_a_grid_can_show() {
    let mut panel = panel(feed(10, 0, Weekday::Monday, AgendaFeed::NoFile));
    panel.focus = Target::Title;
    panel.on_key(PanelKey::Enter);
    for _ in 0..400 {
        panel.on_key(PanelKey::PageDown);
    }
    assert_eq!(panel.view, View::Year(2200));
    for _ in 0..400 {
        panel.on_key(PanelKey::PageUp);
    }
    assert_eq!(panel.view, View::Year(1900));
    panel.focus = Target::Title;
    panel.on_key(PanelKey::Enter);
    for _ in 0..3000 {
        panel.on_key(PanelKey::PageDown);
    }
    let (year, month) = panel.shown;
    let first = CivilDate::new(year, month, 1).expect("a month");
    assert!(panel.days.contains(&first), "the grid is the title's month");
    assert_eq!(panel.title(), super::words::month_title(Catalog::english(), year, month));
    assert_eq!(year, 2200);
    let window = Window::around(date(10, 5)).expect("a window");
    assert!(!window.contains(first));
}

#[test]
fn an_agenda_turned_off_shows_the_month_alone_with_no_link() {
    let off = panel(feed(10, 0, Weekday::Monday, AgendaFeed::Off));
    let none = panel(feed(10, 0, Weekday::Monday, AgendaFeed::NoFile));
    assert!(!off.link_shown() && none.link_shown());
    assert_eq!(off.size(), none.size(), "the date-only calendar either way");
    assert!(!off.focus_order().contains(&Target::Link));
}

/// Today and its window, the selected day moved by `keys`.
fn moved(keys: &[(PanelKey, usize)]) -> super::CalendarPanel {
    let mut panel = panel(feed(10, 0, Weekday::Monday, agenda_of(WEEKLY)));
    for (key, times) in keys {
        for _ in 0..*times {
            panel.on_key(*key);
        }
    }
    panel
}

#[test]
fn a_selection_too_far_from_the_month_shown_moves_onto_it_and_the_cue_ends() {
    // 1 September 2026, before the window, then March 2025 and March 2028.
    for (key, months, year) in [(PanelKey::PageUp, 18, 2025), (PanelKey::PageDown, 18, 2028)] {
        let mut panel = moved(&[(PanelKey::Left, 34)]);
        assert_eq!(panel.selected, date(9, 1));
        for _ in 0..months {
            panel.on_key(key);
        }
        assert_eq!(panel.shown, (year, 3));
        assert_ne!(panel.selected, date(9, 1), "it came along with the months");
        assert_eq!(panel.selected.day, 1, "the same day number");
        let range = panel.wanted_range().expect("a range to read");
        let window = Window::around(date(10, 5)).expect("a window");
        let read = range.contains(panel.selected) || window.contains(panel.selected);
        assert!(read, "{:?} is read: the cue ends", panel.selected);
        assert!(range.contains(panel.days[0]) && range.contains(panel.days[41]));
        let Target::Day(cell) = panel.focus else {
            panic!("the focus is on a day");
        };
        let first = CivilDate::new(year, 3, 1).expect("a day");
        let expected = if panel.days.contains(&panel.selected) { panel.selected } else { first };
        assert_eq!(panel.days[cell], expected, "the focus ring follows the selection or the month");
    }
}

#[test]
fn a_selection_near_the_month_shown_is_read_with_it() {
    // 20 November 2027, past the window, then one month on.
    let mut panel = moved(&[(PanelKey::Down, 58), (PanelKey::Right, 5)]);
    let chosen = CivilDate::new(2027, 11, 20).expect("a day");
    assert_eq!(panel.selected, chosen);
    let window = Window::around(date(10, 5)).expect("a window");
    assert!(window.contains(panel.days[0]) && !window.contains(panel.days[41]), "a grid half read");
    assert!(panel.wanted_range().is_some(), "half read is not read");
    panel.step(1);
    assert_eq!(panel.selected, chosen, "near enough: it stays");
    let range = panel.wanted_range().expect("a range to read");
    assert!(range.contains(chosen) && range.contains(panel.days[41]));
    let Target::Day(cell) = panel.focus else {
        panic!("the focus is on a day");
    };
    assert_eq!(panel.days[cell], CivilDate::new(2027, 12, 1).expect("a day"), "off the grid: on the 1st");
}

#[test]
fn page_keys_move_the_selection_a_month_keeping_its_day_number_held_to_the_month() {
    // 31 October 2026, then the shorter November, then back.
    let mut panel = moved(&[(PanelKey::Down, 3), (PanelKey::Right, 5)]);
    let last = CivilDate::new(2026, 10, 31).expect("a day");
    assert_eq!(panel.selected, last);
    panel.on_key(PanelKey::PageDown);
    assert_eq!(panel.selected, CivilDate::new(2026, 11, 30).expect("a day"), "held to the month's last");
    assert_eq!(panel.shown, (2026, 11), "the grid shows the day the agenda names");
    panel.on_key(PanelKey::PageUp);
    assert_eq!(panel.selected, CivilDate::new(2026, 10, 30).expect("a day"), "the day number held, not the old one");
    for _ in 0..14 {
        panel.on_key(PanelKey::PageUp);
    }
    assert_eq!(panel.shown, (panel.selected.year, panel.selected.month), "never a day from another month");
}
