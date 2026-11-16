//! What the writer is asked to take out of a store at the person's word: one
//! module's entries by id, how far the purge reaches, and who hears how it
//! went. The purge runs on the writer's thread, after every record handed to
//! it before, so an entry added after the removal was asked is folded in
//! first and stays: only the ids named go. The answer says whether every id
//! named is gone from the store, which is what lets the UI thread stop hiding
//! them, or show them again when the store kept them.

// -- Std Imports --
use std::path::Path;
use std::sync::Arc;

// -- Crate Imports --
use crate::config::module_history::{EntryId, HistoryModule, PURGE_PAUSE, Purge, PurgeScope, purge};

/// Who hears how a purge went.
pub(in crate::app) type PurgeReply = Arc<dyn Fn(PurgeDone) + Send + Sync>;

/// Entries to take out of one module's store.
#[derive(Clone)]
pub(in crate::app) struct PurgeOrder {
    pub(in crate::app) module: HistoryModule,
    pub(in crate::app) ids: Vec<EntryId>,
    pub(in crate::app) scope: PurgeScope,
    /// Told how it went; none as the process ends, when nobody listens.
    pub(in crate::app) reply: Option<PurgeReply>,
}

/// How a purge went: whether every id it named is gone from the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PurgeDone {
    pub(in crate::app) ids: Vec<EntryId>,
    pub(in crate::app) gone: bool,
}

/// Carry out `order` on the store in `folder` at `now` (seconds since 1970
/// UTC), and tell its reply how it went. A store that refused keeps every
/// entry, and says why once here.
pub(super) fn serve_purge(order: PurgeOrder, folder: &Path, now: i64) {
    let PurgeOrder { module, ids, scope, reply } = order;
    let gone = match purge(module, folder, &ids, scope, now, PURGE_PAUSE) {
        Ok(Purge { store, .. }) => ids.iter().all(|id| !store.holds(id) || store.is_removed(id)),
        Err(refused) => {
            eprintln!("hexway: {}'s history kept the entries asked to go: {refused}", module.name());
            false
        }
    };
    if let Some(reply) = reply {
        reply(PurgeDone { ids, gone });
    }
}
