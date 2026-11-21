//! The history window's list as data, and nothing of how it draws: what an
//! entry is for the filters, the counts the rail shows, the search over the
//! rows in memory (names, paths and values, folded so case and accents never
//! matter, every word of the search found), the four sorts, and the day groups
//! of a list sorted by time. The local date is handed in, so a list grouped
//! across midnight is as testable as any other.

// -- Crate Imports --
use crate::calendar::CivilDate;
use crate::locale::folded_text;
use crate::ui::HistoryRow;

pub use super::kind::HistoryKind;

/// What is amiss with the file behind a picture, as the strip over a grid
/// cell's well says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    Changed,
    Missing,
    DriveAbsent,
    /// A clipboard-only image the cap let go.
    NotKept,
    Network,
}

/// What a line of the detail sheet is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactLabel {
    Kind,
    Pixels,
    Length,
    Size,
    Location,
    Mode,
    Lines,
    Characters,
    /// Whether the text read from the screen is kept.
    Text,
}

/// A line of the detail sheet, or a note the sheet's preview carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// A label and its value, as the application worded it.
    Row(FactLabel, String),
    /// The day and time the entry was made, which the window writes.
    Taken,
    /// The day and time a still was last edited, written the same way; its
    /// cell carries a pen mark.
    Edited { day: Option<CivilDate>, at: Option<(u8, u8)> },
    /// The preview says the text of this entry was not kept.
    TextNotKept,
    /// The preview says the text was left out for being past the size kept.
    TextTooLong,
}

/// A filter of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryFilter {
    All,
    Screenshots,
    Recordings,
    Text,
    Colours,
    /// The colours the person starred; it sits under Colours.
    Favourites,
    Measures,
}

impl HistoryFilter {
    /// The rail's rows, top to bottom.
    pub const RAIL: [HistoryFilter; 7] = [
        HistoryFilter::All,
        HistoryFilter::Screenshots,
        HistoryFilter::Recordings,
        HistoryFilter::Text,
        HistoryFilter::Colours,
        HistoryFilter::Favourites,
        HistoryFilter::Measures,
    ];

    /// Whether the filter lets `item` through.
    pub fn admits(self, item: &WindowItem) -> bool {
        match self {
            HistoryFilter::All => item.kind.on_timeline(),
            HistoryFilter::Screenshots => item.kind == HistoryKind::Screenshot,
            HistoryFilter::Recordings => item.kind == HistoryKind::Recording,
            HistoryFilter::Text => item.kind == HistoryKind::Text,
            HistoryFilter::Colours => item.kind.is_colour(),
            HistoryFilter::Favourites => item.kind == HistoryKind::Favourite,
            HistoryFilter::Measures => item.kind == HistoryKind::Measure,
        }
    }

    /// The filter's place in the rail.
    pub fn place(self) -> usize {
        HistoryFilter::RAIL.iter().position(|filter| *filter == self).unwrap_or(0)
    }
}

/// How the list is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistorySort {
    #[default]
    Newest,
    Oldest,
    Name,
    /// Largest first; what has no size comes last.
    Size,
}

impl HistorySort {
    /// The next sort in the order a click on the strip's link goes through.
    pub fn next(self) -> HistorySort {
        match self {
            HistorySort::Newest => HistorySort::Oldest,
            HistorySort::Oldest => HistorySort::Name,
            HistorySort::Name => HistorySort::Size,
            HistorySort::Size => HistorySort::Newest,
        }
    }

    /// Whether the list is grouped by day under this sort.
    pub fn groups_by_day(self) -> bool {
        matches!(self, HistorySort::Newest | HistorySort::Oldest)
    }
}

/// One entry of the list: its row as the panel words it, and what the
/// window filters, searches, sorts and groups by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowItem {
    pub row: HistoryRow,
    pub kind: HistoryKind,
    /// A colour the person starred.
    pub favourite: bool,
    /// The local day it was made on, when it has one.
    pub day: Option<CivilDate>,
    /// What the Name sort orders by.
    pub name: String,
    /// What the Size sort orders by, in bytes; none for an entry with no file
    /// or image.
    pub bytes: Option<u64>,
    /// The words the search looks in: its name, its path, its value.
    pub search: Vec<String>,
    /// What the strip over its cell's well says of its file, when it says
    /// anything.
    pub strip: Option<Strip>,
    /// The hour and minute it was made at, local time.
    pub at: Option<(u8, u8)>,
    /// The lines of its detail sheet, top to bottom.
    pub facts: Vec<Fact>,
    /// Whether its file is missing (Remove missing takes it) or there as
    /// captured (it may be deleted); whether it is a kept clipboard image.
    pub missing: bool,
    pub deletable: bool,
    pub kept_image: bool,
}

impl WindowItem {
    /// Whether the still was edited after it was captured.
    pub fn edited(&self) -> bool {
        self.facts.iter().any(|fact| matches!(fact, Fact::Edited { .. }))
    }

    /// The value of the row labelled `label` among its facts.
    pub fn fact(&self, label: FactLabel) -> Option<&str> {
        self.facts.iter().find_map(|fact| match fact {
            Fact::Row(held, value) if *held == label => Some(value.as_str()),
            _ => None,
        })
    }
}

/// A day group of a list sorted by time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayGroup {
    Today,
    Yesterday,
    /// The five days before yesterday.
    ThisWeek,
    Earlier,
}

/// The group of an entry made on `day`, seen on `today`. A day with no
/// local date, and any day a week back or more, is Earlier; a day after
/// today (a clock set back since) is Today.
pub fn day_group(day: Option<CivilDate>, today: CivilDate) -> DayGroup {
    match day.map(|made| today.day_number() - made.day_number()) {
        Some(days) if days <= 0 => DayGroup::Today,
        Some(1) => DayGroup::Yesterday,
        Some(2..=6) => DayGroup::ThisWeek,
        _ => DayGroup::Earlier,
    }
}

/// A run of the shown entries under one header, or all of them under none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub group: Option<DayGroup>,
    /// The date Today and Yesterday carry in their header.
    pub date: Option<CivilDate>,
    /// Places in the model's items, in the order shown.
    pub items: Vec<usize>,
}

/// An item and its words folded for the search.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    item: WindowItem,
    folded: String,
}

/// Every entry the history holds, newest first, and the local day it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryModel {
    entries: Vec<Entry>,
    today: CivilDate,
}

impl HistoryModel {
    /// A model over `items`, newest first, seen on `today`.
    pub fn new(items: Vec<WindowItem>, today: CivilDate) -> HistoryModel {
        let entries = items
            .into_iter()
            .map(|item| {
                let folded = folded_text(&item.search.join("\n"));
                Entry { item, folded }
            })
            .collect();
        HistoryModel { entries, today }
    }

    pub fn item(&self, place: usize) -> Option<&WindowItem> {
        self.entries.get(place).map(|entry| &entry.item)
    }

    /// Every entry, newest first, whatever is filtered or searched.
    pub fn items(&self) -> impl Iterator<Item = &WindowItem> {
        self.entries.iter().map(|entry| &entry.item)
    }

    /// How many entries each filter of the rail lets through, in rail order,
    /// whatever is searched.
    pub fn counts(&self) -> [usize; 7] {
        HistoryFilter::RAIL.map(|filter| self.entries.iter().filter(|entry| filter.counts(&entry.item)).count())
    }

    /// The places of the entries `filter` admits that hold every word of
    /// `search`, in the order `sort` gives.
    pub fn shown(&self, filter: HistoryFilter, search: &str, sort: HistorySort) -> Vec<usize> {
        let words: Vec<String> = search.split_whitespace().map(folded_text).collect();
        let mut shown: Vec<usize> = (0..self.entries.len())
            .filter(|place| {
                let entry = &self.entries[*place];
                filter.admits(&entry.item) && words.iter().all(|word| entry.folded.contains(word.as_str()))
            })
            .collect();
        match sort {
            HistorySort::Newest => {}
            HistorySort::Oldest => shown.reverse(),
            HistorySort::Name => shown.sort_by_cached_key(|place| folded_text(&self.entries[*place].item.name)),
            HistorySort::Size => shown.sort_by_key(|place| std::cmp::Reverse(self.entries[*place].item.bytes)),
        }
        shown
    }

    /// `shown` as sections: one per run of a day group under a sort by time,
    /// a single headerless one under the others.
    pub fn sections(&self, shown: &[usize], sort: HistorySort) -> Vec<Section> {
        if shown.is_empty() {
            return Vec::new();
        }
        if !sort.groups_by_day() {
            return vec![Section { group: None, date: None, items: shown.to_vec() }];
        }
        let mut sections: Vec<Section> = Vec::new();
        for place in shown {
            let made = self.entries[*place].item.day;
            let group = day_group(made, self.today);
            match sections.last_mut() {
                Some(last) if last.group == Some(group) => last.items.push(*place),
                _ => {
                    let date = match group {
                        DayGroup::Today => Some(self.today),
                        DayGroup::Yesterday => self.today.add_days(-1),
                        DayGroup::ThisWeek | DayGroup::Earlier => None,
                    };
                    sections.push(Section { group: Some(group), date, items: vec![*place] });
                }
            }
        }
        sections
    }
}
