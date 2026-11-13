//! The reader's gate on one store: a stat of its `history.ini` and its spool
//! folder, and a read only when that stat changed since the last read that
//! went through. A store whose read fails keeps what it last showed; the
//! stat it failed at is kept with a retry time, so the same failing store is
//! read again at most once every `RETRY_AFTER`, while one whose stat moves
//! is read at once. The failure is said once, until a read goes through.

// -- Std Imports --
use std::path::Path;
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::feed::within_cap;
use super::store_watch::{StoreStamp, store_stamp};
use crate::config::module_history::{HistoryEntry, HistoryModule, read_history, spool_folder};

/// How long a store whose read failed is left before it is read again at
/// the same stat.
pub(super) const RETRY_AFTER: Duration = Duration::from_secs(5);

/// One store as a stat sees it: its file and its spool folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StoreSeen {
    store: StoreStamp,
    spool: Option<SystemTime>,
}

impl StoreSeen {
    pub(super) fn of(folder: &Path) -> StoreSeen {
        let spool = std::fs::metadata(spool_folder(folder)).and_then(|metadata| metadata.modified()).ok();
        StoreSeen { store: store_stamp(folder), spool }
    }
}

/// What the reader knows of one store's reads.
#[derive(Default)]
pub(super) struct StoreGate {
    /// The stat of the last read that went through; `None` before one.
    read: Option<StoreSeen>,
    /// The stat a read failed at, and when it may be tried again.
    failed: Option<(StoreSeen, SystemTime)>,
    /// The failure was said: said again only after a read went through.
    said: bool,
}

impl StoreGate {
    /// `module`'s entries in `folder`, within its cap, when its stat `seen`
    /// changed since the last read and a read may be tried at `now`; `None`
    /// when nothing is to be read, or the read failed.
    pub(super) fn read(
        &mut self,
        module: HistoryModule,
        folder: &Path,
        seen: StoreSeen,
        (now, seconds): (SystemTime, i64),
    ) -> Option<Vec<HistoryEntry>> {
        if self.read == Some(seen) || !self.may_retry(seen, now) {
            return None;
        }
        match read_history(folder, seconds) {
            Ok(read) => {
                (self.read, self.failed, self.said) = (Some(seen), None, false);
                Some(within_cap(module, read.entries))
            }
            Err(error) => {
                self.failed = Some((seen, now + RETRY_AFTER));
                if !std::mem::replace(&mut self.said, true) {
                    eprintln!("hexway: {}'s history could not be read ({error}); it shows what it last read", module.name());
                }
                None
            }
        }
    }

    /// Whether a store now at `seen` may be read at `now`: not while it is
    /// at the stat a read failed at and its retry time has not come. A clock
    /// set back reads at once.
    fn may_retry(&self, seen: StoreSeen, now: SystemTime) -> bool {
        match self.failed {
            Some((failed, retry_at)) if failed == seen => {
                now >= retry_at || retry_at.duration_since(now).is_ok_and(|wait| wait > RETRY_AFTER)
            }
            _ => true,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RETRY_AFTER, StoreGate, StoreSeen};
    use crate::config::module_history::{HistoryModule, store_path};
    use crate::config::scratch::ScratchDirectory;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    // 2026-11-13T09:00:00Z.
    const NOW: u64 = 1_794_560_400;

    fn at(seconds: u64) -> (SystemTime, i64) {
        (UNIX_EPOCH + Duration::from_secs(NOW + seconds), (NOW + seconds) as i64)
    }

    #[test]
    fn a_store_that_fails_is_tried_again_once_its_retry_time_comes_or_its_stat_moves() {
        let scratch = ScratchDirectory::new("module_history_store_gate");
        let module = HistoryModule::Hexspan;
        // A folder where the store is: every read fails with an I/O error.
        std::fs::create_dir_all(store_path(&scratch.path)).expect("a folder in its place");
        let mut gate = StoreGate::default();
        let failing = StoreSeen::of(&scratch.path);
        assert_eq!(gate.read(module, &scratch.path, failing, at(0)), None);
        let retry_at = gate.failed.expect("the failure is kept").1;
        assert_eq!(retry_at, at(0).0 + RETRY_AFTER);
        assert!(gate.said);
        for seconds in [1, 4] {
            assert_eq!(gate.read(module, &scratch.path, failing, at(seconds)), None);
            assert_eq!(gate.failed.map(|(_, retry)| retry), Some(retry_at), "not tried at {seconds} s");
        }
        assert_eq!(gate.read(module, &scratch.path, failing, at(5)), None);
        assert_eq!(gate.failed.map(|(_, retry)| retry), Some(at(5).0 + RETRY_AFTER), "tried again at 5 s");
        assert!(gate.may_retry(failing, at(0).0 - Duration::from_secs(60)), "a clock set back tries at once");

        // The store comes back: its stat moved, so it is read at once.
        std::fs::remove_dir(store_path(&scratch.path)).expect("removed");
        std::fs::write(store_path(&scratch.path), "[history]\nschema = 1\n").expect("written");
        let back = StoreSeen::of(&scratch.path);
        assert_ne!(back, failing);
        assert_eq!(gate.read(module, &scratch.path, back, at(6)), Some(Vec::new()), "read before the retry time");
        assert!(gate.failed.is_none() && !gate.said, "cleared by a read that went through");
        assert_eq!(gate.read(module, &scratch.path, back, at(7)), None, "unchanged: not read again");
    }
}
