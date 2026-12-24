//! The history as the UI thread holds it: the listed items, last used first,
//! and each one's text folded for the search. The store's worker makes a new
//! one after each change and hands it over whole.

// -- Std Imports --
use std::collections::{BTreeSet, HashMap};

// -- Crate Imports --
use crate::config::{Contents, StoreCondition};
use crate::hexboard::{Haystack, Item};

/// Its `Debug` form gives sizes in place of anything copied, as an item's does.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "no panel lists the history yet"))]
pub(super) struct HistoryModel {
    /// How the store read. While it is `Rebuilt` the pins may be lost and the
    /// limits remove nothing.
    pub(super) condition: StoreCondition,
    pub(super) items: Vec<Item>,
    /// Runs beside `items`. The words for a kind are the panel's to add.
    pub(super) haystacks: Vec<Haystack>,
    /// The items whose file is damaged.
    #[expect(dead_code, reason = "no panel lists the history yet")]
    pub(super) damaged: BTreeSet<u64>,
    /// How many items the limits would remove at once, too many to go before
    /// the person agrees; 0 when none wait.
    pub(super) held: usize,
}

impl HistoryModel {
    /// The model of `contents`. What `previous` folded is taken over: an
    /// item's text never changes.
    pub(super) fn following(previous: Option<&HistoryModel>, contents: &Contents, held: usize) -> HistoryModel {
        let folded: HashMap<u64, &Haystack> =
            previous.into_iter().flat_map(|model| model.items.iter().map(|item| item.id).zip(&model.haystacks)).collect();
        let haystack = |item: &Item| folded.get(&item.id).map_or_else(|| Haystack::of(item, &[]), |held| (*held).clone());
        let items: Vec<Item> = contents.entries.iter().map(|entry| entry.item.clone()).collect();
        HistoryModel {
            condition: contents.condition,
            haystacks: items.iter().map(haystack).collect(),
            items,
            damaged: contents.entries.iter().filter(|entry| entry.damaged).map(|entry| entry.item.id).collect(),
            held,
        }
    }
}
