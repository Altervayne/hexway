//! The history as a panel lists it: the items, last used first, and each
//! one's text folded for the search. It is shared whole, never changed.

// -- Std Imports --
use std::collections::HashMap;

// -- Crate Imports --
use super::item::Item;
use super::search::{Haystack, search};

/// Its `Debug` form gives sizes in place of anything copied, as an item's does.
#[derive(Debug, Default)]
pub struct Listed {
    items: Vec<Item>,
    /// Runs beside `items`.
    haystacks: Vec<Haystack>,
}

impl Listed {
    /// The list of `items`. What `previous` folded is taken over: an item's
    /// text never changes.
    pub fn following(previous: &Listed, items: Vec<Item>) -> Listed {
        let folded: HashMap<u64, &Haystack> = previous.items.iter().map(|item| item.id).zip(&previous.haystacks).collect();
        let haystack = |item: &Item| folded.get(&item.id).map_or_else(|| Haystack::of(item), |held| (*held).clone());
        Listed { haystacks: items.iter().map(haystack).collect(), items }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// The items `keep` lets through that hold every word of `query`, best
    /// first.
    pub fn find(&self, query: &str, keep: impl Fn(&Item) -> bool) -> Vec<&Item> {
        search(&self.items, &self.haystacks, query, keep).into_iter().map(|at| &self.items[at]).collect()
    }
}
