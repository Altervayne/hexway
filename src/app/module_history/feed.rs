//! The modules' history as one list, newest first: Hexsnap's and Hexspan's
//! entries and Hexpick's colours, each store kept within its count cap. A
//! list orders by when each thing was made, never by when it was written,
//! so an entry made while the clock was set back sorts by its own time; two
//! made in the same second order by id. A colour listed without the time
//! it was picked has no place in time: it follows the rest, in Hexpick's
//! order, for the views that list every colour (`FeedItem::is_untimed`).

// -- Std Imports --
use std::cmp::Reverse;
use std::sync::Arc;

// -- Crate Imports --
use crate::config::module_history::{HistoryEntry, HistoryModule};
use crate::config::{HexColour, Module};

/// The `picked` of a colour Hexpick lists without a time: it has no place in
/// time, and follows every other item of the list.
pub(in crate::app) const UNTIMED: i64 = 0;

/// One thing in the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum FeedItem {
    Entry(HistoryEntry),
    /// A colour Hexpick picked, at `picked` (seconds since 1970 UTC), or
    /// listed without a time (`UNTIMED`).
    Colour { colour: HexColour, picked: i64 },
}

impl FeedItem {
    /// Whether it is a colour listed without a time, which the timeline
    /// (the bar's panel, the window's All) leaves out.
    pub(in crate::app) fn is_untimed(&self) -> bool {
        matches!(self, FeedItem::Colour { picked: UNTIMED, .. })
    }

    /// The module that made it.
    pub(in crate::app) fn module(&self) -> Module {
        match self {
            FeedItem::Entry(entry) => match entry.kind().module() {
                HistoryModule::Hexsnap => Module::Hexsnap,
                HistoryModule::Hexspan => Module::Hexspan,
            },
            FeedItem::Colour { .. } => Module::Hexpick,
        }
    }

    /// When it was made, in seconds since 1970 UTC.
    pub(in crate::app) fn created(&self) -> i64 {
        match self {
            FeedItem::Entry(entry) => entry.created,
            FeedItem::Colour { picked, .. } => *picked,
        }
    }

    /// Whether `other` is this same thing, whatever was read of it since: an
    /// entry by its id, a colour by its value and when it was picked.
    pub(in crate::app) fn is_same(&self, other: &FeedItem) -> bool {
        match (self, other) {
            (FeedItem::Entry(one), FeedItem::Entry(two)) => one.id == two.id,
            (FeedItem::Colour { colour, picked }, FeedItem::Colour { colour: other, picked: at }) => colour == other && picked == at,
            _ => false,
        }
    }

    /// What orders two made in the same second: an entry's id, a colour's
    /// `#RRGGBB`.
    fn tiebreak(&self) -> String {
        match self {
            FeedItem::Entry(entry) => entry.id.to_string(),
            FeedItem::Colour { colour, .. } => colour.canonical_text(),
        }
    }
}

/// The newest `module.count_cap()` of `entries`, newest first.
pub(super) fn within_cap(module: HistoryModule, mut entries: Vec<HistoryEntry>) -> Vec<HistoryEntry> {
    entries.sort_by(|left, right| right.created.cmp(&left.created).then_with(|| right.id.cmp(&left.id)));
    entries.truncate(module.count_cap());
    entries
}

/// One list of `stores`' entries and the `colours` with a time, newest
/// first, then the colours without one in the order Hexpick lists them.
pub(super) fn merged(stores: &[&[HistoryEntry]], colours: &[(HexColour, Option<i64>)]) -> Vec<FeedItem> {
    let entries = stores.iter().flat_map(|entries| entries.iter().cloned().map(FeedItem::Entry));
    let timed = colours.iter().filter_map(|(colour, picked)| Some(FeedItem::Colour { colour: *colour, picked: (*picked)? }));
    let mut items: Vec<FeedItem> = entries.chain(timed).collect();
    items.sort_by_cached_key(|item| Reverse((item.created(), item.tiebreak())));
    items.extend(colours.iter().filter(|(_, picked)| picked.is_none()).map(|(colour, _)| FeedItem::Colour { colour: *colour, picked: UNTIMED }));
    items
}

/// `feed` with the colours in `picks` (each colour and the instant it was
/// picked at) that it does not hold at that time or later: each replaces the
/// older place of its colour, so a colour picked a moment ago is listed
/// before the history file says so.
pub(super) fn with_picks(feed: Arc<[FeedItem]>, picks: &[(HexColour, i64)]) -> Arc<[FeedItem]> {
    let holds = |colour: &HexColour, at: i64| feed.iter().any(|item| matches!(item, FeedItem::Colour { colour: held, picked } if held == colour && *picked >= at));
    let needed: Vec<(HexColour, i64)> = picks.iter().copied().filter(|(colour, at)| !holds(colour, *at)).collect();
    if needed.is_empty() {
        return feed;
    }
    let replaced = |item: &FeedItem| needed.iter().any(|(colour, _)| matches!(item, FeedItem::Colour { colour: held, .. } if held == colour));
    let (untimed, mut timed): (Vec<FeedItem>, Vec<FeedItem>) = feed.iter().filter(|item| !replaced(item)).cloned().partition(FeedItem::is_untimed);
    timed.extend(needed.iter().map(|(colour, at)| FeedItem::Colour { colour: *colour, picked: *at }));
    timed.sort_by_cached_key(|item| Reverse((item.created(), item.tiebreak())));
    timed.extend(untimed);
    Arc::from(timed)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FeedItem, UNTIMED, merged, with_picks, within_cap};
    use std::sync::Arc;
    use crate::app::module_history::entries::entry_of_measure;
    use crate::config::module_history::{EntryId, HistoryEntry, HistoryModule};
    use crate::config::{HexColour, RulerMode};

    // 2026-11-13T09:00:00Z.
    const NOON: i64 = 1_794_560_400;

    fn measure(made: i64, process: u32, counter: u16) -> HistoryEntry {
        let id = EntryId::from_parts(made, process, counter).expect("in range");
        entry_of_measure(id, made, RulerMode::Box, (1, 1), "1 x 1")
    }

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    fn times(items: &[FeedItem]) -> Vec<i64> {
        items.iter().map(FeedItem::created).collect()
    }

    #[test]
    fn the_list_orders_by_when_each_was_made_even_with_the_clock_set_back() {
        // Written in this order: the third made after the clock went back an hour.
        let first = measure(NOON, 1, 1);
        let second = measure(NOON + 60, 1, 2);
        let set_back = measure(NOON - 3_600, 1, 3);
        let snaps = [second.clone()];
        let spans = [first.clone(), set_back.clone()];
        let colours = [(colour("#F28C28"), Some(NOON + 30)), (colour("#111111"), Some(NOON - 7_200))];
        let items = merged(&[&snaps, &spans], &colours);
        assert_eq!(times(&items), [NOON + 60, NOON + 30, NOON, NOON - 3_600, NOON - 7_200]);
        assert_eq!(items[3], FeedItem::Entry(set_back), "by its own time, not its place in the store");
    }

    #[test]
    fn two_made_in_the_same_second_order_by_id_whatever_their_store() {
        let early = measure(NOON, 0x0000_00aa, 1);
        let late = measure(NOON, 0x0000_00bb, 1);
        let same_colour = (colour("#3CC4D8"), Some(NOON));
        let (early_store, late_store) = ([early.clone()], [late.clone()]);
        let one = merged(&[&early_store, &late_store], &[same_colour]);
        let other = merged(&[&late_store, &early_store], &[same_colour]);
        assert_eq!(one, other, "the same list whichever store comes first");
        let ids: Vec<String> = one.iter().filter_map(|item| match item {
            FeedItem::Entry(entry) => Some(entry.id.to_string()),
            FeedItem::Colour { .. } => None,
        }).collect();
        assert_eq!(ids, [late.id.to_string(), early.id.to_string()], "the greater id first, newest first");
    }

    #[test]
    fn a_colour_without_a_time_follows_the_list_in_hexpicks_order_and_is_known_for_it() {
        let colours = [(colour("#111111"), None), (colour("#222222"), Some(NOON)), (colour("#333333"), None)];
        let items = merged(&[], &colours);
        assert_eq!(
            items,
            [
                FeedItem::Colour { colour: colour("#222222"), picked: NOON },
                FeedItem::Colour { colour: colour("#111111"), picked: UNTIMED },
                FeedItem::Colour { colour: colour("#333333"), picked: UNTIMED },
            ]
        );
        assert_eq!(items.iter().map(FeedItem::is_untimed).collect::<Vec<_>>(), [false, true, true]);
    }

    #[test]
    fn a_pick_made_here_replaces_the_older_place_of_its_colour_until_the_list_holds_it() {
        let listed = [(colour("#111111"), Some(NOON)), (colour("#222222"), Some(NOON - 60)), (colour("#333333"), None)];
        let feed: Arc<[FeedItem]> = Arc::from(merged(&[], &listed));
        let again = with_picks(Arc::clone(&feed), &[(colour("#222222"), NOON + 30), (colour("#444444"), NOON + 31)]);
        let order: Vec<(String, i64)> = again
            .iter()
            .map(|item| match item {
                FeedItem::Colour { colour, picked } => (colour.canonical_text(), *picked),
                FeedItem::Entry(_) => unreachable!("colours only"),
            })
            .collect();
        assert_eq!(
            order,
            [("#444444".to_owned(), NOON + 31), ("#222222".to_owned(), NOON + 30), ("#111111".to_owned(), NOON), ("#333333".to_owned(), UNTIMED)],
            "newest first, a repeat moved up and never doubled, the untimed last"
        );
        let held = with_picks(Arc::clone(&feed), &[(colour("#111111"), NOON - 5)]);
        assert!(Arc::ptr_eq(&held, &feed), "a list that holds the pick, or a later one, is left as it is");
    }

    #[test]
    fn a_store_shows_its_newest_entries_within_its_count_cap() {
        let entries: Vec<HistoryEntry> = (0..210u16).map(|index| measure(NOON + i64::from(index), 2, index)).collect();
        let kept = within_cap(HistoryModule::Hexspan, entries);
        assert_eq!(kept.len(), 200);
        assert_eq!((kept[0].created, kept[199].created), (NOON + 209, NOON + 10), "the oldest ten left out");
    }
}
