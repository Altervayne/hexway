//! The calendar's pure parts on the UI thread: what a tick moved and when a
//! zone counts as new, the offset read to the quarter hour, the event the
//! bar names, each file's state as shown, the wait before a held file is read
//! again, and which bars show the world clocks.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::agenda_watch::{next_retry, retry_wait};
use super::calendar_feed::file_state;
use super::next_event::next_event;
use super::world_clocks::shows_world_clocks;
use super::moment::{Moment, MomentChange, moment_at};
use super::{CalendarState, SlotReport};
use crate::calendar::{
    CalendarFile, CivilDate, Fetched, FileIdentity, FileState, FixedOffset, MergedAgenda, Stopwatch,
    Window, ZoneProvider, ZoneRules,
};
use crate::config::{BarLineup, BarModule, BarModules};
use crate::platform::LocalTime;
use crate::ui::{AgendaFileState, CalendarNow};

fn day(month: u8, day: u8) -> CivilDate {
    CivilDate::new(2026, month, day).expect("a date")
}

#[test]
fn a_tick_says_what_moved_and_a_moved_offset_is_a_new_zone() {
    let mut calendar = CalendarState::new();
    let at = |today, minute, offset| Moment { today, minute, offset };
    let first = calendar.moment_ticked(at(day(10, 5), 600, 7200));
    assert!(first.first && first.minute_moved && !first.day_turned && !first.zone_moved);
    assert_eq!(calendar.moment_ticked(at(day(10, 5), 600, 7200)), MomentChange::default());
    let minute = calendar.moment_ticked(at(day(10, 5), 601, 7200));
    assert!(minute.minute_moved && !minute.day_turned);
    let epoch = calendar.zone_epoch;
    let moved = calendar.moment_ticked(at(day(10, 5), 601, 3600));
    assert!(moved.zone_moved && !moved.minute_moved);
    assert_eq!(calendar.zone_epoch, epoch + 1, "a moved offset expands again");
    let midnight = calendar.moment_ticked(at(day(10, 6), 0, 3600));
    assert!(midnight.day_turned && midnight.minute_moved && !midnight.zone_moved);
    let region = calendar.region();
    calendar.time_changed(region);
    assert_eq!(calendar.zone_epoch, epoch + 2, "Windows' notice is a new zone too");
    assert!(calendar.moment_ticked(at(day(10, 6), 0, 3600)).first);
}

#[test]
fn the_clock_s_card_follows_midnight_and_each_minute_and_rests_between() {
    let mut calendar = CalendarState::new();
    let mut ticked = |today, minute| calendar.moment_ticked(Moment { today, minute, offset: 0 }).moves_clock_card();
    ticked(day(10, 4), 1439);
    assert!(!ticked(day(10, 4), 1439), "a second alone redraws nothing");
    assert!(ticked(day(10, 5), 0), "midnight");
    assert!(ticked(day(10, 6), 0), "the same minute of another day, after a sleep");
    assert!(ticked(day(10, 6), 1), "the world clocks' times");
}

#[test]
fn the_panel_shows_seconds_in_console_or_when_the_clock_does() {
    use super::calendar_feed::{feed_of, panel_shows_seconds};
    use crate::calendar::WeekRule;
    use crate::config::{ThemeRules, resolve, store_from_text};
    use crate::ui::AgendaFeed;
    let look_of = |text: &str| {
        let layer = store_from_text(text).look().clone();
        resolve(&layer, &Default::default(), &[], ThemeRules::UNCHECKED).settings.look
    };
    // The feed the panel is handed, not just the rule behind it.
    let fed = |text: &str| {
        let now = CalendarNow { today: day(10, 5), second: 600 };
        feed_of(&look_of(text), (now, WeekRule::ISO), (AgendaFeed::Off, Vec::new())).seconds
    };
    assert!(fed("[look]\nstart_style = premium\n[clock]\nseconds = yes\n"), "premium with seconds on");
    assert!(fed("[look]\nstart_style = console\n"), "console");
    assert!(!fed("[look]\nstart_style = premium\n[clock]\nseconds = no\n"), "premium with seconds off");
    let shows = |text: &str| panel_shows_seconds(&look_of(text));
    assert!(shows("[look]\nstart_style = console\n"), "console always");
    assert!(shows("[look]\nstart_style = console\n[clock]\nseconds = no\n"), "whatever the clock says");
    assert!(shows("[look]\nstart_style = premium\n[clock]\nseconds = yes\n"), "premium with seconds on");
    assert!(!shows("[look]\nstart_style = premium\n[clock]\nseconds = no\n"), "premium with seconds off");
    assert!(!shows(""), "nothing set");
}

#[test]
fn the_offset_is_read_to_the_quarter_hour() {
    let time = LocalTime {
        hour: 10,
        minute: 0,
        second: 0,
        day: 5,
        month: 10,
        day_of_week: 1,
        year: 2026,
    };
    let wall = crate::calendar::WallTime {
        date: day(10, 5),
        second: 36_000,
    }
    .wall_seconds();
    for offset in [19_800, 20_700, -12_600, 3600] {
        let (now, read) = moment_at(&time, wall - offset + 7).expect("a moment");
        assert_eq!(read, offset);
        assert_eq!(now.today, day(10, 5));
    }
}

/// The agenda of a little file, read with the local zone at UTC.
fn merged() -> MergedAgenda {
    struct Utc;
    impl ZoneProvider for Utc {
        fn resolve(&self, _id: &str) -> Option<Box<dyn ZoneRules>> {
            None
        }
        fn local(&self) -> Box<dyn ZoneRules> {
            Box::new(FixedOffset(0))
        }
    }
    let ics = b"BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261005\r\nSUMMARY:Release week\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T093000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T110000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T140000\r\nSUMMARY:Design\\nreview\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261006T000200\r\nSUMMARY:Night deploy\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";
    let mut file = CalendarFile::default();
    let identity = FileIdentity { size: 1, modified: None };
    let mut answers = vec![Fetched::Bytes(ics.to_vec(), identity)].into_iter();
    let stopwatch = || -> Box<dyn Stopwatch> { Box::new(std::time::Instant::now()) };
    let window = Window::around(day(10, 5)).expect("a window");
    file.refresh(&mut || answers.next().unwrap_or(Fetched::Missing), &|_| {}, &Utc, window, &stopwatch);
    MergedAgenda::merge(&[file.agenda.as_ref().expect("read")])
}

#[test]
fn the_bar_names_a_timed_event_in_its_last_ten_minutes_on_one_line() {
    let merged = merged();
    let at = |date, hour: u32, minute: u32, second: u32| CalendarNow {
        today: date,
        second: hour * 3600 + minute * 60 + second,
    };
    assert_eq!(next_event(&merged, at(day(10, 5), 9, 20, 0)).as_deref(), Some("Standup"));
    assert_eq!(next_event(&merged, at(day(10, 5), 9, 19, 59)), None, "ten minutes and a second away");
    assert_eq!(next_event(&merged, at(day(10, 5), 9, 30, 0)), None, "started");
    assert_eq!(next_event(&merged, at(day(10, 5), 10, 55, 0)).as_deref(), Some(""), "no title");
    assert_eq!(next_event(&merged, at(day(10, 5), 13, 55, 0)).as_deref(), Some("Design review"));
    assert_eq!(next_event(&merged, at(day(10, 5), 23, 55, 0)).as_deref(), Some("Night deploy"));
    assert_eq!(next_event(&merged, at(day(10, 4), 23, 55, 0)), None, "an all-day event is never named");
}

#[test]
fn each_file_reads_as_its_state_and_an_outdated_report_as_reading() {
    let report = |state| SlotReport {
        state,
        ..SlotReport::default()
    };
    let table = [
        (report(Some(FileState::Ready)), false, AgendaFileState::Reading),
        (report(None), true, AgendaFileState::Reading),
        (report(Some(FileState::Unread)), true, AgendaFileState::Reading),
        (report(Some(FileState::Ready)), true, AgendaFileState::Ready),
        (report(Some(FileState::Stale)), true, AgendaFileState::Stale),
        (report(Some(FileState::InUse)), true, AgendaFileState::InUse),
        (report(Some(FileState::Missing)), true, AgendaFileState::Missing),
        (report(Some(FileState::NoAccess)), true, AgendaFileState::Unreadable),
        (report(Some(FileState::TooSlow)), true, AgendaFileState::Unreadable),
    ];
    for (report, current, state) in table {
        assert_eq!(file_state(report, current), state, "{report:?} {current}");
    }
    let refused = SlotReport {
        refused: Some(super::Refusal::NotLocal),
        ..report(Some(FileState::Ready))
    };
    assert_eq!(file_state(refused, true), AgendaFileState::Unreadable);
}

#[test]
fn a_held_file_waits_longer_each_time_up_to_half_a_minute() {
    let waits: Vec<u64> = std::iter::successors(Some(next_retry(None)), |last| Some(next_retry(Some(*last))))
        .take(6)
        .map(|wait| wait.as_secs())
        .collect();
    assert_eq!(waits, [2, 4, 8, 16, 30, 30]);
    assert_eq!(next_retry(Some(Duration::from_secs(29))), Duration::from_secs(30));
    let four = Some(Duration::from_secs(4));
    assert_eq!(retry_wait(true, true, four), Some(Duration::from_secs(8)));
    assert_eq!(retry_wait(true, false, four), None, "the agenda hidden: the waiting stops");
    assert_eq!(retry_wait(false, true, four), None, "nothing held: the waiting stops");
}

#[test]
fn only_a_bar_with_a_start_button_and_a_clock_shows_the_world_clocks() {
    let lineup = |modules: &[BarModule]| BarLineup::home(BarModules::of(modules));
    let alone = |modules: &[BarModule]| shows_world_clocks(&lineup(modules), &lineup(modules));
    assert!(alone(&[BarModule::StartButton, BarModule::Clock]));
    assert!(alone(&[BarModule::StartButton, BarModule::Date]));
    assert!(!alone(&[BarModule::Clock]), "a minimal bar keeps to the time");
    assert!(!alone(&[BarModule::StartButton, BarModule::Windows]));
    let (dock, top_bar) = (lineup(&[BarModule::StartButton]), lineup(&[BarModule::Clock]));
    assert!(shows_world_clocks(&top_bar, &dock), "Start is on the dock below");
    assert!(!shows_world_clocks(&dock, &dock), "the dock has no clock");
}
