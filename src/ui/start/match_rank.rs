//! How results rank: a match at the start of a name, then at the start of a
//! word, then anywhere, with what was opened lately first within each rank;
//! otherwise the list keeps its own order. Names fold as the query does, case,
//! accents and ligatures away, and a match covers whole characters of the
//! name.

// -- Crate Imports --
use super::catalog::{Entry, EntryRun};
use crate::config::TileTarget;
use crate::locale::locate;

/// The entries whose title holds `needle`, best first, each with its matched
/// run.
pub(super) fn rank(entries: Vec<Entry>, needle: &[char], recent: &[TileTarget]) -> Vec<Entry> {
    let recency = |entry: &Entry| {
        let target = match &entry.run {
            EntryRun::Open(target, _) | EntryRun::Command(target) => target,
            EntryRun::Quick(..) | EntryRun::SwitchTo(_) | EntryRun::NewWindow(_) => {
                return usize::MAX;
            }
        };
        recent
            .iter()
            .position(|opened| opened == target)
            .unwrap_or(usize::MAX)
    };
    let mut ranked: Vec<(u8, usize, Entry)> = entries
        .into_iter()
        .filter_map(|mut entry| {
            let (start, end, rank) = locate(&entry.title, needle)?;
            entry.matched = (start, end);
            Some((rank, recency(&entry), entry))
        })
        .collect();
    ranked.sort_by_key(|(rank, recency, _)| (*rank, *recency));
    ranked.into_iter().map(|(_, _, entry)| entry).collect()
}
