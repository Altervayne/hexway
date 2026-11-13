//! A store as a stat sees it, the size and write time of its `history.ini`,
//! and the writer's memory of a store whose fold was refused: no fold is
//! tried on it until that stamp changes. The reader's gate takes the same
//! stamp.

// -- Std Imports --
use std::path::Path;
use std::time::SystemTime;

// -- Crate Imports --
use crate::config::module_history::store_path;

/// The size and write time of a store's `history.ini`; `None` when it is
/// not there or a stat cannot reach it.
pub(super) type StoreStamp = Option<(u64, Option<SystemTime>)>;

/// What the writer remembers of one store.
#[derive(Default)]
pub(super) struct StoreWatch {
    pub(super) refused_at: Option<StoreStamp>,
    /// A failed save was said: said again only after a fold went through.
    pub(super) failure_said: bool,
}

impl StoreWatch {
    /// A store whose fold was refused when it read `stamp`.
    #[cfg(test)]
    pub(super) fn refused(stamp: StoreStamp) -> StoreWatch {
        StoreWatch { refused_at: Some(stamp), failure_said: false }
    }

    /// Whether a fold may be tried on a store that now reads `stamp`.
    pub(super) fn may_fold(&mut self, stamp: StoreStamp) -> bool {
        if self.refused_at.as_ref().is_some_and(|refused| *refused == stamp) {
            return false;
        }
        self.refused_at = None;
        true
    }
}

/// The size and write time of the store in `folder`, when it is there.
pub(super) fn store_stamp(folder: &Path) -> StoreStamp {
    let metadata = std::fs::metadata(store_path(folder)).ok()?;
    Some((metadata.len(), metadata.modified().ok()))
}
