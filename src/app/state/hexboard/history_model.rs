//! The history as the UI thread holds it: the listed items, and how the store
//! stands. The store's worker makes a new one after each change and hands it
//! over whole.

// -- Std Imports --
use std::collections::BTreeSet;
use std::sync::Arc;

// -- Crate Imports --
use crate::config::{Contents, StoreCondition};
use crate::hexboard::{AskedLimits, Limits, Listed};

/// What the store's keeper knows past the list itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Standing {
    /// How many items the limits would remove at once, too many to go before
    /// the person agrees; 0 when none wait.
    pub(super) held: usize,
    /// The limits those wait for.
    pub(super) about: AskedLimits,
    /// The limits in force, while some wait those before the lowered ones.
    pub(super) in_force: Option<Limits>,
    /// Another program holds the file of an item that was removed.
    pub(super) in_use: bool,
    /// A clear took the items and not yet the old list of them.
    pub(super) list_left: bool,
    /// The last write did not go.
    pub(super) unsaved: bool,
    /// The history before this one could not be opened, and the person was not
    /// told yet.
    pub(super) key_lost: bool,
}

/// Its `Debug` form gives sizes in place of anything copied, as an item's does.
#[derive(Clone, Debug)]
pub(super) struct HistoryModel {
    /// How the store read. While it is `Rebuilt` the pins may be lost and the
    /// limits remove nothing.
    pub(super) condition: StoreCondition,
    /// The items, last used first, as the panel shares them.
    pub(super) listed: Arc<Listed>,
    /// The items whose file is damaged.
    #[expect(dead_code, reason = "the panel does not mark a damaged item yet")]
    pub(super) damaged: BTreeSet<u64>,
    pub(super) standing: Standing,
}

impl HistoryModel {
    /// The model of `contents`, what `previous` folded for the search taken
    /// over.
    pub(super) fn following(previous: Option<&HistoryModel>, contents: &Contents, standing: Standing) -> HistoryModel {
        let items = contents.entries.iter().map(|entry| entry.item.clone()).collect();
        let nothing = Listed::default();
        HistoryModel {
            condition: contents.condition,
            listed: Arc::new(Listed::following(previous.map_or(&nothing, |model| &model.listed), items)),
            damaged: contents.entries.iter().filter(|entry| entry.damaged).map(|entry| entry.item.id).collect(),
            standing,
        }
    }
}
