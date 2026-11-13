//! The modules' history as the UI thread knows it from the reader's
//! answers: the newest whole list, the state of each file checked (kept
//! until it is checked again, so a row scrolled back into view does not
//! flicker), and the space the clipboard-only images take. A file newly
//! found missing or changed is handed back once, for its thumbnails to be
//! deleted.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::feed::FeedItem;
use super::reader::ReadAnswer;
use crate::config::module_history::{EntryBody, EntryId, FileState, HistoryEntry};

/// What the answers so far said.
#[derive(Debug, Default)]
pub(in crate::app) struct KnownHistory {
    feed: Option<Arc<[FeedItem]>>,
    states: Vec<(EntryId, FileState)>,
    payload_bytes: u64,
    /// Counts the answers that changed the list or a file's state.
    revision: u64,
}

impl KnownHistory {
    /// How many answers changed what the rows show: the list, or the state
    /// of a file.
    pub(in crate::app) fn revision(&self) -> u64 {
        self.revision
    }

    /// Take in `answer`; the entries whose file it found missing or changed,
    /// not known so before, with that state: their thumbnails go.
    pub(in crate::app) fn take(&mut self, answer: ReadAnswer) -> Vec<(EntryId, FileState)> {
        let moved = answer.feed.as_deref().is_some_and(|feed| self.feed.as_deref() != Some(feed))
            || answer.states.iter().any(|(id, state)| self.state_of(id) != Some(state));
        if moved {
            self.revision += 1;
        }
        if let Some(feed) = answer.feed {
            let listed = |id: &EntryId| feed.iter().any(|item| matches!(item, FeedItem::Entry(entry) if entry.id == *id));
            self.states.retain(|(id, _)| listed(id));
            self.feed = Some(feed);
        }
        let mut gone = Vec::new();
        for (id, state) in answer.states {
            let known = self.states.iter_mut().find(|(known, _)| *known == id);
            let burns = matches!(state, FileState::Missing | FileState::Changed { .. });
            let same = known.as_ref().is_some_and(|was| std::mem::discriminant(&was.1) == std::mem::discriminant(&state));
            if burns && !same {
                gone.push((id.clone(), state.clone()));
            }
            match known {
                Some(known) => known.1 = state,
                None => self.states.push((id, state)),
            }
        }
        self.payload_bytes = answer.payload_bytes;
        gone
    }

    /// The whole history, newest first; `None` before the first answer.
    pub(in crate::app) fn feed(&self) -> Option<&Arc<[FeedItem]>> {
        self.feed.as_ref()
    }

    /// Entry `id` as the newest list holds it.
    pub(in crate::app) fn entry(&self, id: &EntryId) -> Option<&HistoryEntry> {
        self.feed.as_deref()?.iter().find_map(|item| match item {
            FeedItem::Entry(entry) if entry.id == *id => Some(entry),
            _ => None,
        })
    }

    /// Entry `id`'s thumbnail revision as last read: 0 for an entry that
    /// keeps none, or one not listed.
    pub(in crate::app) fn thumb_rev(&self, id: &EntryId) -> u32 {
        match self.entry(id).map(|entry| &entry.body) {
            Some(EntryBody::Screenshot(shot)) => shot.thumb_rev,
            _ => 0,
        }
    }

    /// The state of entry `id`'s file, once checked.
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
        let gone = known.take(answer(Some(vec![id(1), id(2)]), vec![(id(1), FileState::Present), (id(2), FileState::Missing)], 40));
        assert_eq!(gone, [(id(2), FileState::Missing)], "found missing: its thumbnails go");
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2));
        let gone = known.take(answer(None, vec![(id(1), FileState::Moved(PathBuf::from(r"D:\b.png"))), (id(2), FileState::Missing)], 40));
        assert!(gone.is_empty(), "missing again: said once");
        assert_eq!(known.state_of(&id(1)), Some(&FileState::Moved(PathBuf::from(r"D:\b.png"))), "checked again");
        assert_eq!(known.state_of(&id(2)), Some(&FileState::Missing), "kept while not checked");
        assert_eq!(known.feed().map(|feed| feed.len()), Some(2), "no list, the last one stays");
        known.take(answer(Some(vec![id(1)]), Vec::new(), 0));
        assert_eq!(known.state_of(&id(2)), None, "gone with its entry");
        assert_eq!(known.payload_bytes(), 0);
    }

    #[test]
    fn the_revision_moves_only_when_the_list_or_a_file_state_does() {
        let mut known = KnownHistory::default();
        known.take(answer(Some(vec![id(1)]), vec![(id(1), FileState::Present)], 0));
        let first = known.revision();
        assert!(first > 0);
        known.take(answer(Some(vec![id(1)]), vec![(id(1), FileState::Present)], 0));
        assert_eq!(known.revision(), first, "the same list and state again changes nothing the rows show");
        known.take(answer(None, vec![(id(1), FileState::Missing)], 0));
        assert_eq!(known.revision(), first + 1, "a file found missing does");
        known.take(answer(Some(vec![id(1), id(2)]), Vec::new(), 0));
        assert_eq!(known.revision(), first + 2, "so does a new entry");
    }

    #[test]
    fn a_drive_not_connected_or_a_file_never_checked_burns_nothing_and_a_change_burns_once() {
        let mut known = KnownHistory::default();
        let quiet = vec![(id(1), FileState::DriveAbsent), (id(2), FileState::NotChecked), (id(3), FileState::Present)];
        assert!(known.take(answer(Some(vec![id(1), id(2), id(3)]), quiet, 0)).is_empty());
        let back = vec![(id(1), FileState::Missing)];
        assert_eq!(known.take(answer(None, back, 0)), [(id(1), FileState::Missing)], "missing once checked again");
        let edited = FileState::Changed { now_at: None };
        assert_eq!(known.take(answer(None, vec![(id(3), edited.clone())], 0)), [(id(3), edited.clone())], "changed: the old pixels go");
        let moved_on = FileState::Changed { now_at: Some(PathBuf::from(r"D:\b.png")) };
        assert!(known.take(answer(None, vec![(id(3), moved_on)], 0)).is_empty(), "still changed: burnt once");
        assert_eq!(known.take(answer(None, vec![(id(3), FileState::Missing)], 0)), [(id(3), FileState::Missing)]);
    }
}
