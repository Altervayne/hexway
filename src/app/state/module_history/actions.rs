//! Deleting an entry's file from the history window, and what the writer
//! and the Recycle Bin's worker answer. Only an entry whose file was last
//! found where and as it was captured, on a fixed disk, is asked of the
//! worker, which looks again right before the file goes; any other
//! (changed, moved, missing, on a drive not there, on a share or a removable
//! drive, a clipboard-only image) is refused at once. A file that went to the
//! bin takes its entry out of the history at once, without an Undo (the bin
//! is where it comes back from), and beside any removal held for Undo, which
//! it never ends; the foot says how many went. A file kept is said there too
//! and its entry stays. A purge the store refused shows its entries again
//! and says so.

// -- Crate Imports --
use super::super::AppState;
use super::panel_rows::row_key;
use crate::app::module_history::{FeedItem, FileRecycler, KnownHistory, RecycleAnswer};
use crate::app::request_worker::take_outcomes;
use crate::config::module_history::{EntryBody, FileReference, FileState};
use crate::platform::SystemEvent;
use crate::ui::HistoryNotice;

/// The file of `item` that may go to the Recycle Bin, as `known` last saw
/// it: a screenshot's or a recording's, found where and as it was captured,
/// on a fixed disk.
pub(super) fn deletable_file<'item>(item: &'item FeedItem, known: &KnownHistory) -> Option<&'item FileReference> {
    let FeedItem::Entry(entry) = item else {
        return None;
    };
    let file = match &entry.body {
        EntryBody::Screenshot(shot) => shot.file.as_ref()?,
        EntryBody::Recording(recording) => recording.file.as_ref()?,
        EntryBody::Text(_) | EntryBody::Measure(_) => return None,
    };
    may_go(known.state_of(&entry.id), known.on_fixed_drive(&entry.id)).then_some(file)
}

/// Whether a file in `state`, on a fixed disk when `fixed`, may go to the
/// Recycle Bin.
fn may_go(state: Option<&FileState>, fixed: bool) -> bool {
    fixed && state == Some(&FileState::Present)
}

/// The keys of the rows whose file went to the bin, as `answer` says, and
/// how many were kept.
fn sorted_answer(answer: RecycleAnswer) -> (Vec<u64>, usize) {
    let kept = answer.iter().filter(|(_, recycled)| !recycled).count();
    (answer.into_iter().filter_map(|(key, recycled)| recycled.then_some(key)).collect(), kept)
}

impl AppState {
    /// Send the files of the entries under `keys` to the Recycle Bin, those
    /// that may go; say how many are kept.
    pub(in crate::app::state) fn delete_history_files(&mut self, keys: &[u64]) {
        let listed = self.module_history.known.feed().cloned();
        let known = &self.module_history.known;
        let mut files = Vec::new();
        for key in keys {
            let item = listed.as_deref().unwrap_or_default().iter().find(|item| row_key(item) == *key);
            if let Some(file) = item.and_then(|item| deletable_file(item, known)) {
                files.push((*key, file.clone()));
            }
        }
        let refused = keys.len() - files.len();
        if !files.is_empty() && !self.ask_recycler(files) {
            return self.say_history_notice(HistoryNotice::NotDeleted(keys.len()));
        }
        if refused > 0 {
            self.say_history_notice(HistoryNotice::NotDeleted(refused));
        }
    }

    /// Hand `files` to the Recycle Bin's worker, started first. Whether it
    /// took them.
    fn ask_recycler(&mut self, files: Vec<(u64, FileReference)>) -> bool {
        if self.module_history.recycler.is_none() {
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a deleted file could not be reported: {error}");
                }
            };
            match FileRecycler::spawn(notify) {
                Ok(worker) => self.module_history.recycler = Some(worker),
                Err(error) => {
                    eprintln!("hexway: {error}; files cannot be deleted from the history");
                    return false;
                }
            }
        }
        if self.module_history.recycler.as_ref().is_some_and(|worker| worker.ask(files)) {
            self.module_history.recycles_asked.push_back(std::time::Instant::now());
            return true;
        }
        eprintln!("hexway: the Recycle Bin's worker stopped, so the files were kept");
        self.module_history.recycler = None;
        self.module_history.recycles_asked.clear();
        false
    }

    /// Take the Recycle Bin's and the writer's answers: a file that went
    /// takes its entry out at once, a removal held for Undo staying held,
    /// and both are said; a purge the store refused shows its entries again
    /// and is said, one that went has the window read the stores again.
    pub(in crate::app::state) fn drain_history_removals(&mut self) {
        let answers = self.module_history.recycler.as_ref().map(FileRecycler::answers).unwrap_or_default();
        for answer in answers {
            self.module_history.recycles_asked.pop_front();
            let (recycled, kept) = sorted_answer(answer);
            let items = self.module_history.items_of(&recycled);
            if !recycled.is_empty() {
                let commit = self.module_history.purge_now(&items);
                self.write_commit(commit);
                self.history_changed();
                self.say_history_notice(HistoryNotice::Recycled(recycled.len()));
            }
            if kept > 0 {
                self.say_history_notice(HistoryNotice::NotDeleted(kept));
            }
        }
        let mut written = false;
        for done in take_outcomes(&self.module_history.purges) {
            if done.gone {
                written = true;
                continue;
            }
            self.module_history.known.kept(&done.ids);
            self.refresh_history_panel(false);
            self.refresh_modules_window(false);
            self.say_history_notice(HistoryNotice::NotRemoved);
        }
        if written {
            self.modules_history_asked_again();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{deletable_file, may_go, sorted_answer};
    use crate::app::module_history::{FeedItem, KnownHistory, ReadAnswer, entry_of_measure};
    use crate::config::module_history::{
        EntryBody, EntryId, FileReference, FileState, HistoryEntry, Payload, Recording, Screenshot, Sound,
    };
    use crate::config::{CaptureMode, RulerMode};
    use std::path::PathBuf;
    use std::sync::Arc;

    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn file() -> FileReference {
        FileReference { path: PathBuf::from(r"C:\Shots\a.png"), size: 9, written: 1, file_id: None, volume: None }
    }

    fn shot(counter: u16, file: Option<FileReference>, payload: Option<Payload>) -> FeedItem {
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 8, height: 8, file, payload, edited: None, thumb_rev: 0 });
        FeedItem::Entry(HistoryEntry { id: id(counter), created: NOON, body })
    }

    /// What the reader said of `items`: every file in `state`, those of
    /// `fixed` on a fixed disk.
    fn known(items: &[FeedItem], state: FileState, fixed: &[u16]) -> KnownHistory {
        let mut known = KnownHistory::default();
        let ids = items.iter().filter_map(|item| match item {
            FeedItem::Entry(entry) => Some(entry.id.clone()),
            FeedItem::Colour { .. } => None,
        });
        let states = ids.map(|id| (id, state.clone())).collect();
        let fixed = fixed.iter().map(|counter| id(*counter)).collect();
        known.take(ReadAnswer { feed: Some(Arc::from(items.to_vec())), states, fixed, payload_bytes: 0, moved: Vec::new() });
        known
    }

    #[test]
    fn only_a_file_found_as_captured_on_a_fixed_disk_may_go_to_the_bin() {
        assert!(may_go(Some(&FileState::Present), true));
        assert!(!may_go(Some(&FileState::Present), false), "a stick, a card, a share: the bin may not take it");
        for refused in [
            None,
            Some(FileState::Changed { now_at: None }),
            Some(FileState::Moved(PathBuf::from(r"D:\b.png"))),
            Some(FileState::Missing),
            Some(FileState::DriveAbsent),
            Some(FileState::NotChecked),
        ] {
            assert!(!may_go(refused.as_ref(), true), "{refused:?}");
        }
        let body = EntryBody::Recording(Recording { file: Some(file()), width: None, height: None, duration_ms: None, sound: Sound::None, recovered: false, edited: None, thumb_rev: 0 });
        let items = vec![
            shot(1, Some(file()), None),
            shot(2, None, Some(Payload::Kept { bytes: 9 })),
            FeedItem::Entry(HistoryEntry { id: id(3), created: NOON, body }),
            FeedItem::Entry(entry_of_measure(id(4), NOON, RulerMode::Box, (1, 1), "1")),
            shot(5, Some(file()), None),
        ];
        let known = known(&items, FileState::Present, &[1, 2, 3, 4]);
        let offered: Vec<bool> = items.iter().map(|item| deletable_file(item, &known).is_some()).collect();
        assert_eq!(offered, [true, false, true, false, false], "a clipboard-only image, a measure, a file off a fixed disk: no");
    }

    #[test]
    fn an_answer_names_the_files_that_went_and_counts_those_kept() {
        assert_eq!(sorted_answer(vec![(1, true), (2, false), (3, true), (4, false)]), (vec![1, 3], 2));
        assert_eq!(sorted_answer(Vec::new()), (Vec::new(), 0));
    }
}
