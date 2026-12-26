//! What the panel writes about an item: its line, what stands in place of a
//! hidden one, its age, the app it came from, and the facts over its preview.

// -- Crate Imports --
use super::{BoardClock, BoardPanel, BoardPreview};
use crate::hexboard::{FILE_NAMES_KEPT, Item, Kind, app_name};
use crate::locale::Catalog;
use crate::ui::copy::{
    BOARD_AGE_HOURS, BOARD_AGE_MINUTES, BOARD_FORMATTED, BOARD_IMAGE_SIZE, BOARD_KIND_COLOUR, BOARD_KIND_FILE, BOARD_KIND_FILES,
    BOARD_KIND_FILES_LEAST, BOARD_KIND_IMAGE, BOARD_KIND_LINK, BOARD_KIND_SIZE, BOARD_KIND_TEXT, BOARD_MORE_FILES, BOARD_MORE_FILES_LEAST,
    HISTORY_DAY_YESTERDAY, HISTORY_LINES, RECORD_MEGABYTES, upper_letter,
};
use crate::ui::hexsnap::file_size_words;
use crate::ui::status::short_date;
use crate::ui::widgets::WEEKDAYS_SHORT;

const MINUTE: u64 = 60_000;
const MEGABYTE: u64 = 1 << 20;
/// The days a weekday's name tells apart.
const NAMED_DAYS: i64 = 7;
/// The most of a file's name shown.
const LONGEST_NAME: usize = 120;

/// The line of `item` in the list.
pub(super) fn line_words(item: &Item, catalog: &Catalog) -> String {
    match (item.kind, item.dimensions) {
        (Kind::Image, Some((width, height))) => catalog.fill(BOARD_IMAGE_SIZE, [&width.to_string(), &height.to_string()]),
        (Kind::Image, None) => catalog.text(BOARD_KIND_IMAGE).to_owned(),
        (Kind::Files, _) => files_words(&item.names, catalog),
        _ => item.head.clone(),
    }
}

fn files_words(names: &[String], catalog: &Catalog) -> String {
    let Some(first) = names.first() else {
        return catalog.text(BOARD_KIND_FILE).to_owned();
    };
    let first: String = first.chars().take(LONGEST_NAME).collect();
    let more = (names.len() - 1).to_string();
    match names.len() {
        1 => first,
        FILE_NAMES_KEPT.. => catalog.fill(BOARD_MORE_FILES_LEAST, [&first, &more]),
        _ => catalog.fill(BOARD_MORE_FILES, [&first, &more]),
    }
}

/// What stands in place of `item` while it is hidden: what it is, and how
/// large, never what it holds.
pub(super) fn hidden_words(item: &Item, catalog: &Catalog) -> String {
    let kind = match item.kind {
        Kind::Text | Kind::Rich => BOARD_KIND_TEXT,
        Kind::Link => BOARD_KIND_LINK,
        Kind::Colour => BOARD_KIND_COLOUR,
        Kind::Image => {
            return catalog.fill(BOARD_KIND_SIZE, [catalog.text(BOARD_KIND_IMAGE), &size_words(item.bytes, catalog)]);
        }
        Kind::Files => {
            return match item.names.len() {
                0 | 1 => catalog.text(BOARD_KIND_FILE).to_owned(),
                count @ FILE_NAMES_KEPT.. => catalog.fill(BOARD_KIND_FILES_LEAST, [&count.to_string()]),
                count => catalog.count(BOARD_KIND_FILES, count, []),
            };
        }
    };
    catalog.text(kind).to_owned()
}

/// A size, to a tenth while it is a few megabytes.
pub(super) fn size_words(bytes: u64, catalog: &Catalog) -> String {
    if !(MEGABYTE..10 * MEGABYTE).contains(&bytes) {
        return file_size_words(bytes, catalog);
    }
    let tenths = (bytes * 10).div_ceil(MEGABYTE);
    let written = format!("{}.{}", tenths / 10, tenths % 10);
    catalog.fill(RECORD_MEGABYTES, [&catalog.decimal_text(&written)])
}

/// How long before `clock` something was used at `used`: the minutes, the
/// hours of today, then the day.
pub(super) fn age_words(used: u64, clock: BoardClock, catalog: &Catalog) -> String {
    let minutes = clock.now.saturating_sub(used) / MINUTE;
    if minutes < 60 {
        return catalog.fill(BOARD_AGE_MINUTES, [&minutes.max(1).to_string()]);
    }
    let (Some(day), Some(today)) = (clock.day(used), clock.day(clock.now)) else {
        return String::new();
    };
    match today.day_number() - day.day_number() {
        ..=0 => catalog.fill(BOARD_AGE_HOURS, [&(minutes / 60).to_string()]),
        1 => catalog.text(HISTORY_DAY_YESTERDAY).to_owned(),
        2..NAMED_DAYS => catalog.text(WEEKDAYS_SHORT[usize::from(day.weekday().index() + 1) % 7]).to_owned(),
        _ => short_date(catalog, day),
    }
}

/// The name of the app `item` came from, its first letter a capital.
pub(super) fn app_words(item: &Item) -> Option<String> {
    let name = app_name(item.source.as_deref()?);
    let first = name.chars().next()?;
    Some(std::iter::once(upper_letter(first)).chain(name.chars().skip(1)).collect())
}

impl BoardPanel {
    /// The facts over the preview of `item`.
    pub(super) fn facts_words(&self, item: &Item) -> String {
        let catalog = self.catalog;
        let mut facts: Vec<String> = app_words(item).into_iter().collect();
        facts.push(age_words(item.used, self.clock, catalog));
        if item.kind == Kind::Image {
            facts.push(size_words(item.bytes, catalog));
        }
        if item.kind == Kind::Rich {
            facts.push(catalog.text(BOARD_FORMATTED).to_owned());
        }
        if let Some(BoardPreview::Text { lines: lines @ 2.., .. }) = self.chosen_preview() {
            facts.push(catalog.count(HISTORY_LINES, *lines, []));
        }
        facts.join(" - ")
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{age_words, app_words, hidden_words, line_words};
    use crate::hexboard::{Item, Kind};
    use crate::locale::Catalog;
    use crate::ui::hexboard::board_harness::{CLOCK, FILES, IMAGE, item, sample_items};

    const HOUR: u64 = 3_600_000;

    #[test]
    fn an_age_is_minutes_then_the_hours_of_today_then_the_day() {
        let french = Catalog::bundled("fr").expect("bundled");
        let ages = |ago| (age_words(CLOCK.now - ago, CLOCK, Catalog::english()), age_words(CLOCK.now - ago, CLOCK, french));
        let minutes = |count: &str| (format!("{count} min"), format!("{count}\u{a0}min"));
        assert_eq!(ages(0), minutes("1"));
        assert_eq!(ages(59 * 60_000), minutes("59"));
        assert_eq!(ages(15 * HOUR), ("15 h".to_owned(), "15\u{a0}h".to_owned()), "since local midnight");
        assert_eq!(ages(16 * HOUR), ("Yesterday".to_owned(), "Hier".to_owned()));
        assert_eq!(ages(48 * HOUR), ("Sun".to_owned(), "dim.".to_owned()));
        assert_eq!(ages(7 * 24 * HOUR).0, "15 Dec");
        assert_eq!(age_words(CLOCK.now + HOUR, CLOCK, Catalog::english()), "1 min", "a clock set back");
    }

    #[test]
    fn a_line_says_what_an_item_holds_and_a_hidden_one_what_it_is() {
        let items = sample_items();
        let of = |id| items.iter().find(|item| item.id == id).expect("listed");
        let words = |item: &Item| (line_words(item, Catalog::english()), hidden_words(item, Catalog::english()));
        assert_eq!(words(of(IMAGE)), ("Image 1920 x 1080".to_owned(), "Image, 1.4 MB".to_owned()));
        assert_eq!(words(of(FILES)), ("ridge-01.jpg +3".to_owned(), "4 files".to_owned()));
        let many = Item { names: vec!["a".to_owned(); 8], ..of(FILES).clone() };
        assert_eq!(words(&many), ("a +7 or more".to_owned(), "8 files or more".to_owned()));
        for kind in [Kind::Text, Kind::Rich, Kind::Link, Kind::Colour] {
            let hidden = hidden_words(&item(1, 1, kind, "zebra", "zebra.exe"), Catalog::english());
            assert!(!hidden.contains("zebra"), "{hidden}");
        }
    }

    #[test]
    fn an_app_is_named_with_a_capital() {
        let from = |source: Option<&str>| app_words(&Item { source: source.map(str::to_owned), ..item(1, 1, Kind::Text, "", "") });
        assert_eq!(from(Some("notepad.exe")).as_deref(), Some("Notepad"));
        assert_eq!(from(Some("WINWORD.EXE")).as_deref(), Some("WINWORD"));
        assert_eq!(from(None), None);
    }
}
