//! The modules' history as the UI thread knows it from the reader's
//! answers: the newest whole list, the state of each file checked (kept
//! until it is checked again, so a row scrolled back into view does not
//! flicker), and the space the clipboard-only images take.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::feed::FeedItem;
use super::reader::ReadAnswer;
use crate::config::module_history::{EntryId, FileState};

/// What the answers so far said.
#[derive(Debug, Default)]
pub(in crate::app) struct KnownHistory {
    feed: Option<Arc<[FeedItem]>>,
    states: Vec<(EntryId, FileState)>,
    payload_bytes: u64,
}

impl KnownHistory {
    /// Take in `answer`.
    pub(in crate::app) fn take(&mut self, answer: ReadAnswer) {
        if let Some(feed) = answer.feed {
            let listed = |id: &EntryId| feed.iter().any(|item| matches!(item, FeedItem::Entry(entry) if entry.id == *id));
            self.states.retain(|(id, _)| listed(id));
            self.feed = Some(feed);
        }
        for (id, state) in answer.states {
            match self.states.iter_mut().find(|(known, _)| *known == id) {
                Some(known) => known.1 = state,
                None => self.states.push((id, state)),
            }
        }
        self.payload_bytes = answer.payload_bytes;
    }

    /// The whole history, newest first; `None` before the first answer.
    #[cfg_attr(not(test), expect(dead_code, reason = "the bar panel and the history window list it (phases 8 and 9)"))]
    pub(in crate::app) fn feed(&self) -> Option<&Arc<[FeedItem]>> {
        self.feed.as_ref()
    }

    /// The state of entry `id`'s file, once checked.
    #[cfg_attr(not(test), expect(dead_code, reason = "the bar panel and the history window draw it (phases 8 and 9)"))]
    pub(in crate::app) fn state_of(&self, id: &EntryId) -> Option<&FileState> {
        self.states.iter().find(|(known, _)| known == id).map(|(_, state)| state)
    }

    /// The bytes the clipboard-only images take.
    #[cfg_attr(not(test), expect(dead_code, reason = "the Screen tools page shows the space used (phase 14)"))]
    pub(in crate::app) fn payload_bytes(&self) -> u64 {
        self.payload_bytes
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::KnownHistory;
    use crate::app::module_history::entries::entry_of_measure;
    use crate::app::module_history::feed::FeedItem;
    use crate::app::module_history::reader::ReadAnswer;
    use crate::config::RulerMode;
    use crate::config::module_history::{EntryId, FileState};
    use std::path::PathBuf;
    use std::sync::Arc;

    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn answer(feed: Option<Vec<EntryId>>, states: Vec<(EntryId, FileState)>, payload_bytes: u64) -> ReadAnswer {
        let feed = feed.map(|ids| {
            ids.into_iter().map(|id| FeedItem::Entry(entry_of_measure(id, NOON, RulerMode::Box, (1, 1), "1"))).collect::<Arc<[FeedItem]>>()
        });
        ReadAnswer { feed, states, payload_bytes, moved: Vec::new() }
    }

    #[test]
    fn states_are_kept_until_checked_again_and_dropped_with_their_entry() {
        let mut known = KnownHistory::default();
        assert!(known.feed().is_none());
        known.take(answer(Some(vec![id(1), id(2)]), vec![(id(1), FileState::Present), (id(2), FileState::Missing)], 40));
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2));
        known.take(answer(None, vec![(id(1), FileState::Moved(PathBuf::from(r"D:\b.png")))], 40));
        assert_eq!(known.state_of(&id(1)), Some(&FileState::Moved(PathBuf::from(r"D:\b.png"))), "checked again");
        assert_eq!(known.state_of(&id(2)), Some(&FileState::Missing), "kept while not checked");
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2), "no list, the last one stays");
        known.take(answer(Some(vec![id(1)]), Vec::new(), 0));
        assert_eq!(known.state_of(&id(2)), None, "gone with its entry");
        assert_eq!(known.payload_bytes(), 0);
    }
}
