//! The history as the UI thread holds it: the listed items, and how the store
//! stands. The store's worker makes a new one after each change and hands it
//! over whole.

// -- Std Imports --
use std::collections::BTreeSet;
use std::sync::Arc;

// -- Crate Imports --
use crate::config::{Contents, StoreCondition};
use crate::hexboard::Listed;

/// Its `Debug` form gives sizes in place of anything copied, as an item's does.
#[derive(Clone, Debug)]
pub(super) struct HistoryModel {
    /// How the store read. While it is `Rebuilt` the pins may be lost and the
    /// limits remove nothing.
    #[cfg_attr(not(test), expect(dead_code, reason = "the panel does not say how the store stands yet"))]
    pub(super) condition: StoreCondition,
    /// The items, last used first, as the panel shares them.
    pub(super) listed: Arc<Listed>,
    /// The items whose file is damaged.
    #[expect(dead_code, reason = "the panel does not mark a damaged item yet")]
    pub(super) damaged: BTreeSet<u64>,
    /// How many items the limits would remove at once, too many to go before
    /// the person agrees; 0 when none wait.
    #[cfg_attr(not(test), expect(dead_code, reason = "the panel does not ask about them yet"))]
    pub(super) held: usize,
}

impl HistoryModel {
    /// The model of `contents`, what `previous` folded for the search taken
    /// over.
    pub(super) fn following(previous: Option<&HistoryModel>, contents: &Contents, held: usize) -> HistoryModel {
        let items = contents.entries.iter().map(|entry| entry.item.clone()).collect();
        let nothing = Listed::default();
        HistoryModel {
            condition: contents.condition,
            listed: Arc::new(Listed::following(previous.map_or(&nothing, |model| &model.listed), items)),
            damaged: contents.entries.iter().filter(|entry| entry.damaged).map(|entry| entry.item.id).collect(),
            held,
        }
    }
}
