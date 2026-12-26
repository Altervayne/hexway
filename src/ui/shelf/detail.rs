//! The line under a file's name in its slot: how large it is and when it was
//! put on the shelf, or why it does not open.

// -- Crate Imports --
use crate::calendar::WallTime;
use crate::locale::Catalog;
use crate::ui::copy::{
    SHELF_DETAIL, SHELF_DRIVE_ABSENT, SHELF_HOURS, SHELF_MINUTES, SHELF_MISSING, SHELF_NOW, SHELF_YESTERDAY,
};
use crate::ui::hexsnap::file_size_words;
use crate::ui::status::short_date;
use crate::ui::widgets::WEEKDAYS;

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const WEEK_DAYS: i64 = 7;

/// What is known of a file on the shelf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShelfFacts {
    pub bytes: Option<u64>,
    /// When it was put there, in seconds since 1970 UTC.
    pub added: Option<i64>,
    pub missing: bool,
    pub drive_absent: bool,
}

/// How long ago `added` was at `now`, both in UTC, `offset` being the local
/// time's: in minutes, hours, days by name, then the date.
fn age_words(added: i64, now: i64, offset: i64, catalog: &Catalog) -> Option<String> {
    let past = (now - added).max(0);
    let day = |instant: i64| WallTime::from_wall_seconds(instant.min(now) + offset).map(|wall| wall.date);
    let (today, then) = (day(now)?, day(added)?);
    let days = today.day_number() - then.day_number();
    Some(match (past, days) {
        (..MINUTE, _) => catalog.text(SHELF_NOW).to_owned(),
        (..HOUR, _) => catalog.fill(SHELF_MINUTES, [&(past / MINUTE).to_string()]),
        (_, 0) => catalog.fill(SHELF_HOURS, [&(past / HOUR).to_string()]),
        (_, 1) => catalog.text(SHELF_YESTERDAY).to_owned(),
        // Monday is the first of the days, Sunday of their names.
        (_, ..WEEK_DAYS) => catalog.text(WEEKDAYS[(then.weekday() as usize + 1) % WEEKDAYS.len()]).to_owned(),
        _ => short_date(catalog, then),
    })
}

/// The line for a file of `facts` at the UTC second `now`, `offset` being the
/// local time's: the longest first, then what stands in for it where that has
/// no room.
pub fn shelf_detail(facts: ShelfFacts, (now, offset): (i64, i64), catalog: &Catalog) -> Vec<String> {
    if facts.missing {
        return vec![catalog.text(SHELF_MISSING).to_owned()];
    }
    if facts.drive_absent {
        return vec![catalog.text(SHELF_DRIVE_ABSENT).to_owned()];
    }
    let size = facts.bytes.map(|bytes| file_size_words(bytes, catalog));
    let age = facts.added.and_then(|added| age_words(added, now, offset, catalog));
    let both = size.as_ref().zip(age.as_ref()).map(|(size, age)| catalog.fill(SHELF_DETAIL, [size, age]));
    [both, age, size].into_iter().flatten().collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShelfFacts, shelf_detail};
    use crate::locale::Catalog;

    // 2026-11-13T09:00:00Z, a Friday.
    const NOW: i64 = 1_794_560_400;

    fn said(back: i64, offset: i64, language: &str) -> String {
        let facts = ShelfFacts { bytes: Some(612 * 1024), added: Some(NOW - back), ..ShelfFacts::default() };
        shelf_detail(facts, (NOW, offset), Catalog::bundled(language).expect("bundled"))[0].clone()
    }

    #[test]
    fn a_file_says_its_size_and_how_long_ago_it_came_by_the_local_day() {
        let hours = 3600;
        for (back, words) in [
            (-50, "612 KB, just now"),
            (240, "612 KB, 4 min ago"),
            (3 * hours, "612 KB, 3 h ago"),
            (10 * hours, "612 KB, yesterday"),
            (3 * 24 * hours, "612 KB, Tuesday"),
            (5 * 24 * hours, "612 KB, Sunday"),
            (7 * 24 * hours, "612 KB, 6 Nov"),
        ] {
            assert_eq!(said(back, 0, "en"), words, "{back}");
        }
        assert_eq!(said(10 * hours, 2 * hours, "en"), "612 KB, 10 h ago", "still that day there");
        assert_eq!(said(240, 0, "fr"), "612\u{A0}Ko, il y a 4\u{A0}min");
    }

    #[test]
    fn a_file_that_is_gone_says_so_alone_and_one_with_nothing_known_says_nothing() {
        let english = Catalog::english();
        let gone = ShelfFacts { bytes: Some(1), added: Some(NOW), missing: true, drive_absent: false };
        assert_eq!(shelf_detail(gone, (NOW, 0), english), ["Moved or deleted"]);
        let away = ShelfFacts { drive_absent: true, ..ShelfFacts::default() };
        assert_eq!(shelf_detail(away, (NOW, 0), english), ["Drive missing"]);
        assert!(shelf_detail(ShelfFacts::default(), (NOW, 0), english).is_empty());
    }
}
