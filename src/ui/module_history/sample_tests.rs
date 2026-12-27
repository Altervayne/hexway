//! Entries for the history window's tests: a list that mirrors what a
//! person's day looks like (screenshots, recordings, text, colours and
//! measures over a week and more), and longer lists of one kind.

// -- Crate Imports --
use super::model::{Fact, FactLabel, HistoryKind, WindowItem};
use super::state::HistoryWindowFeed;
use crate::calendar::CivilDate;
use crate::config::{CopyFormat, ModuleSet};
use crate::ui::{DetailInk, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well};

/// The day the sample list is seen on, a Monday.
pub(in crate::ui) const TODAY: CivilDate = CivilDate { year: 2026, month: 11, day: 9 };

/// `days` before `TODAY`.
pub(in crate::ui) fn days_ago(days: i64) -> CivilDate {
    TODAY.add_days(-days).expect("a date in range")
}

fn action(act: RowAct, enabled: bool) -> RowAction {
    RowAction { act, enabled }
}

fn item(row: HistoryRow, kind: HistoryKind, day: CivilDate) -> WindowItem {
    let name = row.title.clone();
    WindowItem {
        row,
        kind,
        favourite: false,
        day: Some(day),
        name,
        bytes: None,
        search: Vec::new(),
        strip: None,
        at: Some((14, 52)),
        facts: Vec::new(),
        missing: false,
        deletable: false,
        kept_image: false,
    }
}

fn fact(label: FactLabel, value: &str) -> Fact {
    Fact::Row(label, value.to_owned())
}

fn row(key: u64, well: Well, title: &str, detail: &str) -> HistoryRow {
    HistoryRow {
        key,
        well,
        thumb: RowThumb::None,
        length: None,
        title: title.to_owned(),
        dimmed: false,
        detail: RowDetail { mark: None, ink: DetailInk::Secondary, text: detail.to_owned() },
        actions: Vec::new(),
        primary: None,
        open: None,
    }
}

/// A screenshot saved as `path`, `bytes` big: it leads with Edit and keeps
/// Open for the menu.
pub(in crate::ui) fn shot(key: u64, path: &str, day: CivilDate, bytes: u64) -> WindowItem {
    let name = path.rsplit('\\').next().unwrap_or(path);
    let mut made_row = row(key, Well::Picture, name, "1920 x 1080 - 14:52");
    made_row.thumb = RowThumb::Loading;
    made_row.actions = vec![action(RowAct::CopyImage, true), action(RowAct::ShowInFolder, true)];
    made_row.primary = Some(action(RowAct::Edit, true));
    made_row.open = Some(action(RowAct::Open, true));
    let mut made = item(made_row, HistoryKind::Screenshot, day);
    made.bytes = Some(bytes);
    made.search = vec![name.to_owned(), path.to_owned()];
    made.facts = vec![
        fact(FactLabel::Kind, "Screenshot"),
        Fact::Taken,
        fact(FactLabel::Pixels, "1920 x 1080"),
        fact(FactLabel::Size, "1 MB"),
        fact(FactLabel::Location, path),
    ];
    made
}

/// A recording saved as `path`.
pub(in crate::ui) fn recording(key: u64, path: &str, day: CivilDate, bytes: u64) -> WindowItem {
    let name = path.rsplit('\\').next().unwrap_or(path);
    let mut made_row = row(key, Well::Video, name, "0:42 - 14:48");
    made_row.thumb = RowThumb::Loading;
    made_row.length = Some("0:42".to_owned());
    made_row.actions = vec![action(RowAct::Edit, true), action(RowAct::CopyFile, true), action(RowAct::ShowInFolder, true)];
    made_row.primary = Some(action(RowAct::Open, true));
    let mut made = item(made_row, HistoryKind::Recording, day);
    made.bytes = Some(bytes);
    made.search = vec![name.to_owned(), path.to_owned()];
    made.facts = vec![
        fact(FactLabel::Kind, "Recording"),
        Fact::Taken,
        fact(FactLabel::Pixels, "1920 x 1080"),
        fact(FactLabel::Length, "0:42"),
        fact(FactLabel::Size, "48 MB"),
        fact(FactLabel::Location, path),
    ];
    made
}

/// Text read from the screen: it has no name, a path or a value.
pub(in crate::ui) fn text(key: u64, day: CivilDate) -> WindowItem {
    let made_row = row(key, Well::Letters, "Text from screen", "3 lines - 118 characters - 14:31");
    let mut made = item(made_row, HistoryKind::Text, day);
    made.search = vec!["Text from screen".to_owned()];
    made.facts = vec![fact(FactLabel::Lines, "3"), fact(FactLabel::Characters, "118"), Fact::Taken, Fact::TextNotKept];
    made
}

/// A picked colour, `value` as `#RRGGBB`.
pub(in crate::ui) fn colour(key: u64, value: &str, rgb: (u8, u8, u8), day: CivilDate, favourite: bool) -> WindowItem {
    let mut made_row = row(key, Well::Colour(rgb.0, rgb.1, rgb.2), value, "Colour - 14:20");
    made_row.actions = vec![action(RowAct::Copy, true), action(RowAct::Star { on: favourite }, true)];
    made_row.primary = made_row.actions.first().copied();
    let mut made = item(made_row, HistoryKind::Colour, day);
    made.favourite = favourite;
    made.search = vec![value.to_owned()];
    made
}

/// A measure copied as `value`.
pub(in crate::ui) fn measure(key: u64, value: &str, day: CivilDate) -> WindowItem {
    let mut made_row = row(key, Well::Ruler, value, "Box, px - 12:40");
    made_row.actions = vec![action(RowAct::Copy, true)];
    made_row.primary = made_row.actions.first().copied();
    let mut made = item(made_row, HistoryKind::Measure, day);
    made.search = vec![value.to_owned()];
    made.facts = vec![fact(FactLabel::Mode, "Box, px"), Fact::Taken];
    made
}

/// Entries of every kind over three weeks, newest first.
pub(in crate::ui) fn sample() -> Vec<WindowItem> {
    let shots = r"C:\Users\ana\Pictures\Screenshots";
    let videos = r"C:\Users\ana\Videos\Captures";
    let mut items = vec![
        shot(1, &format!(r"{shots}\Screenshot 2026-11-09 145204.png"), days_ago(0), 612_000),
        recording(2, &format!(r"{videos}\Screen Recording 2026-11-09 144811.mp4"), days_ago(0), 48_000_000),
        text(3, days_ago(0)),
        colour(4, "#F28C28", (242, 140, 40), days_ago(0), true),
        measure(6, "142 x 68", days_ago(0)),
        shot(8, &format!(r"{shots}\Screenshot 2026-11-09 101530.png"), days_ago(0), 1_400_000),
        shot(9, &format!(r"{shots}\Screenshot 2026-11-08 182244.png"), days_ago(1), 540_000),
        colour(10, "#3CC4D8", (60, 196, 216), days_ago(1), true),
        shot(11, &format!(r"{shots}\Screenshot 2026-11-08 164012.png"), days_ago(1), 388_000),
        recording(12, r"E:\Clips\Screen Recording 2026-11-08 110930.mp4", days_ago(1), 151_000_000),
        shot(13, r"D:\Work\Shots\Screenshot 2026-11-06 091422.png", days_ago(3), 702_000),
        text(14, days_ago(3)),
        measure(15, "960", days_ago(3)),
        shot(17, &format!(r"{shots}\invoice-march-redacted.png"), days_ago(4), 418_000),
        colour(18, "#1E90FF", (30, 144, 255), days_ago(4), false),
        recording(19, &format!(r"{videos}\Screen Recording 2026-10-30 161230.mp4"), days_ago(10), 21_000_000),
        shot(20, r"\\NAS\share\Shots\Screenshot 2026-10-28 134004.png", days_ago(12), 655_000),
        colour(21, "#15120E", (21, 18, 14), days_ago(12), false),
        shot(22, &format!(r"{shots}\Screenshot 2026-10-21 093015.png"), days_ago(19), 1_200_000),
    ];
    // Newest first: the later day, then the lower key.
    items.sort_by_key(|made| (std::cmp::Reverse(made.day), made.row.key));
    items
}

/// `count` screenshots over as many minutes of today, newest first.
pub(in crate::ui) fn many_shots(count: u64) -> Vec<WindowItem> {
    (1..=count)
        .rev()
        .map(|key| shot(key, &format!(r"C:\Shots\Screenshot {key:04}.png"), TODAY, 1000 + key))
        .collect()
}

/// A feed of `items`, seen on `TODAY`, with a capture key.
pub(in crate::ui) fn feed(items: Vec<WindowItem>) -> HistoryWindowFeed {
    HistoryWindowFeed { items, today: TODAY, capture_key: Some("Ctrl+Shift+S".to_owned()), cut: None, read: true, format: CopyFormat::Hex, not_added: ModuleSet::NONE }
}
