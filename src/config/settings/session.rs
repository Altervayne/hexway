//! The settings session: the one path every in-app change to `settings.ini`
//! takes, and the one path every change found on disk takes. A commit applies a
//! step of edits to the store, all or none, and hands back a snapshot to save
//! when saving is allowed. When the disk changed under the session, the disk
//! wins and the edits not yet saved replay on top, so neither a hand edit nor an
//! in-app click is lost. Hexway's own writes are recognised by their bytes and
//! reload nothing.

// -- Crate Imports --
use super::edit::{Edit, EditRefused};
use super::save::{SaveRefused, SaveSnapshot};
use super::store::{SettingsStore, StoreSource};
use crate::config::diagnostic::Diagnostic;

// ###########
// # Session #
// ###########

/// What a commit produced: the snapshot to hand to the writer, and the reason
/// saving is refused the first time that reason comes up.
#[derive(Debug, Default)]
pub struct Committed {
    pub snapshot: Option<SaveSnapshot>,
    pub refused: Option<SaveRefused>,
}

/// What bytes found on disk meant.
#[derive(Debug)]
pub enum DiskChange {
    /// The bytes are the ones Hexway last loaded or wrote: nothing changed.
    Unchanged,
    /// The bytes are a snapshot Hexway handed to the writer: its own save.
    OwnWrite,
    /// The bytes do not decode. The last store read stays in use, and nothing
    /// is saved over the file until it reads again.
    Unreadable { reason: String },
    /// The file changed outside Hexway and was reloaded. Edits not yet saved
    /// were replayed; any that no longer apply were dropped.
    Reloaded {
        committed: Committed,
        dropped_edits: Vec<(Edit, EditRefused)>,
    },
}

/// The live settings store, its unsaved edits, and what Hexway knows of the file
/// on disk.
pub struct SettingsSession {
    store: SettingsStore,
    /// Edits applied but not yet known to be on disk, with their step's revision.
    unsaved: Vec<(u64, Edit)>,
    /// The bytes last loaded or written, `None` when there was no file.
    baseline: Option<Vec<u8>>,
    /// Snapshots handed to the writer and not yet reported saved.
    in_flight: Vec<(u64, Vec<u8>)>,
    next_revision: u64,
    /// Whether a save point can be kept, without which nothing is saved.
    backups_available: bool,
    /// Whether the file on disk no longer decodes, so it must not be saved over.
    disk_unreadable: bool,
    /// Every refusal reason already reported, so each is said once.
    reported_refusals: Vec<SaveRefused>,
}

impl SettingsSession {
    pub fn new(
        store: SettingsStore,
        baseline: Option<Vec<u8>>,
        backups_available: bool,
    ) -> SettingsSession {
        SettingsSession {
            store,
            unsaved: Vec::new(),
            baseline,
            in_flight: Vec::new(),
            next_revision: 1,
            backups_available,
            disk_unreadable: false,
            reported_refusals: Vec::new(),
        }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    /// Apply one step, all of its edits or none, returning the snapshot to save
    /// when saving is allowed. A refused edit leaves the store as it was.
    pub fn commit(&mut self, edits: &[Edit]) -> Result<Committed, EditRefused> {
        let mut store = self
            .store
            .with_edit(*edits.first().ok_or(EditRefused::InvalidValue)?)?;
        for edit in &edits[1..] {
            store = store.with_edit(*edit)?;
        }
        self.store = store;
        let revision = self.next_revision;
        self.next_revision += 1;
        self.unsaved
            .extend(edits.iter().map(|edit| (revision, *edit)));
        Ok(self.snapshot(revision))
    }

    /// The writer put `bytes` on disk for `revision`: that is the new baseline,
    /// and every edit up to it is saved. A save a reload has already overtaken
    /// leaves the baseline alone: the disk moved past those bytes.
    pub fn saved(&mut self, revision: u64, bytes: Vec<u8>) {
        let handed = (revision, bytes);
        if !self.in_flight.contains(&handed) && self.baseline.as_ref() != Some(&handed.1) {
            return;
        }
        self.baseline = Some(handed.1);
        self.unsaved
            .retain(|(edit_revision, _)| *edit_revision > revision);
        self.in_flight
            .retain(|(snapshot_revision, _)| *snapshot_revision > revision);
    }

    /// The file holds `bytes` now (`None`: it was deleted). Hexway's own bytes
    /// change nothing; anything else reloads the store from them and replays
    /// the unsaved edits on top. A deleted file reloads as an empty one, so only
    /// the replayed edits are saved into it.
    pub(in crate::config) fn changed_on_disk(
        &mut self,
        bytes: Option<Vec<u8>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> DiskChange {
        if bytes == self.baseline {
            return DiskChange::Unchanged;
        }
        let own_write = bytes.as_ref().and_then(|bytes| {
            self.in_flight
                .iter()
                .find(|(_, handed)| handed == bytes)
                .map(|(revision, _)| *revision)
        });
        if let (Some(revision), Some(bytes)) = (own_write, &bytes) {
            self.saved(revision, bytes.clone());
            return DiskChange::OwnWrite;
        }

        let mut store = match SettingsStore::from_bytes(bytes.as_deref(), diagnostics) {
            Ok(store) => store,
            Err(undecodable) => {
                self.baseline = bytes;
                self.in_flight.clear();
                self.disk_unreadable = true;
                return DiskChange::Unreadable {
                    reason: undecodable.to_string(),
                };
            }
        };
        self.disk_unreadable = false;
        let mut dropped_edits = Vec::new();
        self.unsaved
            .retain(|(_, edit)| match store.with_edit(*edit) {
                Ok(replayed) => {
                    store = replayed;
                    true
                }
                Err(refused) => {
                    dropped_edits.push((*edit, refused));
                    false
                }
            });
        self.store = store;
        self.baseline = bytes;
        self.in_flight.clear();
        let committed = match self.unsaved.last() {
            Some((revision, _)) => self.snapshot(*revision),
            None => Committed::default(),
        };
        DiskChange::Reloaded {
            committed,
            dropped_edits,
        }
    }

    /// The snapshot of the edits not yet known to be on disk, or nothing when
    /// there are none. A save that found the file changed and reloaded nothing
    /// (it was Hexway's own earlier write) leaves later edits unsaved; this
    /// hands them to the writer again.
    pub fn snapshot_unsaved(&mut self) -> Committed {
        match self.unsaved.last() {
            Some((revision, _)) => self.snapshot(*revision),
            None => Committed::default(),
        }
    }

    /// The snapshot of the store as of `revision`, or the refusal to save it.
    /// A store already identical to the disk is not written at all.
    fn snapshot(&mut self, revision: u64) -> Committed {
        if let Some(refused) = self.save_refusal() {
            let is_new = !self.reported_refusals.contains(&refused);
            if is_new {
                self.reported_refusals.push(refused.clone());
            }
            return Committed {
                snapshot: None,
                refused: is_new.then_some(refused),
            };
        }
        let bytes = self.store.serialise();
        if self.baseline.as_ref() == Some(&bytes) {
            self.saved(revision, bytes);
            return Committed::default();
        }
        self.in_flight.push((revision, bytes.clone()));
        Committed {
            snapshot: Some(SaveSnapshot {
                revision,
                bytes,
                lines: self.store.line_texts(),
                baseline: self.baseline.clone(),
            }),
            refused: None,
        }
    }

    /// Why this store may not be saved, if it may not.
    fn save_refusal(&self) -> Option<SaveRefused> {
        match self.store.source() {
            StoreSource::Unavailable => return Some(SaveRefused::NoSettingsPath),
            StoreSource::FailedToLoad => return Some(SaveRefused::FailedToLoad),
            StoreSource::Absent | StoreSource::Loaded => {}
        }
        if self.disk_unreadable {
            return Some(SaveRefused::FailedToLoad);
        }
        if self.store.starts_with_extra_byte_order_mark() {
            return Some(SaveRefused::ExtraByteOrderMark);
        }
        if let Some(line) = self.store.first_undecodable_line() {
            return Some(SaveRefused::UndecodableLines { line });
        }
        if let Some(found) = self.store.unsupported_schema() {
            return Some(SaveRefused::UnsupportedSchema {
                found: found.to_owned(),
            });
        }
        if !self.backups_available {
            return Some(SaveRefused::NoBackupLocation);
        }
        None
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Committed, DiskChange, SettingsSession};
    use crate::config::look::{BarForm, BarStyle, LookPreset};
    use crate::config::settings::edit::{Edit, EditRefused};
    use crate::config::settings::save::SaveRefused;
    use crate::config::settings::store::{SettingsStore, StoreSource};

    fn loaded(bytes: &[u8]) -> SettingsSession {
        let store = SettingsStore::from_bytes(Some(bytes), &mut Vec::new()).unwrap();
        SettingsSession::new(store, Some(bytes.to_vec()), true)
    }

    fn reloaded(change: DiskChange) -> (Committed, Vec<(Edit, EditRefused)>) {
        match change {
            DiskChange::Reloaded {
                committed,
                dropped_edits,
            } => (committed, dropped_edits),
            other => panic!("expected a reload, got {other:?}"),
        }
    }

    #[test]
    fn a_commit_hands_over_a_snapshot_against_the_loaded_baseline() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        let committed = session.commit(&[Edit::Form(BarForm::Islands)]).unwrap();
        let snapshot = committed.snapshot.expect("saving is allowed");
        assert_eq!(snapshot.bytes, b"[look]\r\nform = islands\r\n");
        assert_eq!(snapshot.lines, ["[look]", "form = islands"]);
        assert_eq!(
            snapshot.baseline.as_deref(),
            Some(&b"[look]\r\nform = docked\r\n"[..])
        );
        assert_eq!(session.store().look().form, Some(BarForm::Islands));
    }

    #[test]
    fn a_refused_step_leaves_the_store_as_it_was() {
        let mut faulted = loaded(b"[look]\r\nbroken\r\n");
        assert_eq!(
            faulted.commit(&[Edit::Form(BarForm::Islands)]).unwrap_err(),
            EditRefused::SectionFaulted { header_line: 1 }
        );
        assert_eq!(faulted.store().line_texts(), ["[look]", "broken"]);
    }

    #[test]
    fn a_store_already_equal_to_the_disk_is_not_written() {
        let mut session = loaded(b"[look]\r\nform = islands\r\n");
        let committed = session.commit(&[Edit::Form(BarForm::Islands)]).unwrap();
        assert!(committed.snapshot.is_none());
        assert!(committed.refused.is_none());
    }

    #[test]
    fn each_refusal_is_reported_once_and_the_change_still_applies() {
        let cases: [(SettingsSession, SaveRefused); 5] = [
            (
                SettingsSession::new(SettingsStore::empty(StoreSource::Unavailable), None, false),
                SaveRefused::NoSettingsPath,
            ),
            (
                SettingsSession::new(SettingsStore::empty(StoreSource::FailedToLoad), None, true),
                SaveRefused::FailedToLoad,
            ),
            (
                loaded(b"# caf\xE9\n[look]\n"),
                SaveRefused::UndecodableLines { line: 1 },
            ),
            (
                loaded(b"[hexway]\nschema = 2\n"),
                SaveRefused::UnsupportedSchema {
                    found: "2".to_owned(),
                },
            ),
            (
                SettingsSession::new(SettingsStore::empty(StoreSource::Absent), None, false),
                SaveRefused::NoBackupLocation,
            ),
        ];
        for (mut session, expected) in cases {
            let first = session
                .commit(&[Edit::BarStyle(BarStyle::Console)])
                .unwrap();
            assert!(first.snapshot.is_none());
            assert_eq!(first.refused, Some(expected.clone()));
            let second = session
                .commit(&[Edit::BarStyle(BarStyle::Premium)])
                .unwrap();
            assert_eq!(second.refused, None, "{expected:?}");
            assert_eq!(session.store().look().bar_style, Some(BarStyle::Premium));
        }
    }

    #[test]
    fn the_disk_wins_and_unsaved_edits_replay_on_top() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        session.commit(&[Edit::Preset(LookPreset::Bridge)]).unwrap();
        let hand_edit = b"; mine\r\n[look]\r\nform = docked\r\nbar_style = console\r\n".to_vec();
        let (committed, dropped) =
            reloaded(session.changed_on_disk(Some(hand_edit.clone()), &mut Vec::new()));
        assert!(dropped.is_empty());
        let snapshot = committed.snapshot.expect("the replay is saved");
        assert_eq!(snapshot.baseline, Some(hand_edit));
        assert_eq!(
            snapshot.lines,
            [
                "; mine",
                "[look]",
                "form = docked",
                "bar_style = console",
                "preset = bridge"
            ]
        );
    }

    #[test]
    fn a_deleted_file_reloads_empty_and_keeps_only_the_replayed_edit() {
        let mut session = loaded(b"[look]\r\nform = islands\r\nbar_style = console\r\n");
        session.commit(&[Edit::Preset(LookPreset::Mono)]).unwrap();
        let (committed, _) = reloaded(session.changed_on_disk(None, &mut Vec::new()));
        let snapshot = committed.snapshot.expect("the replay is saved");
        assert_eq!(snapshot.baseline, None);
        assert!(
            snapshot
                .lines
                .ends_with(&["[look]".to_owned(), "preset = mono".to_owned()])
        );
        assert!(!snapshot.lines.iter().any(|line| line.contains("console")));
    }

    #[test]
    fn an_edit_whose_section_became_faulted_is_dropped_and_reported() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        session.commit(&[Edit::Form(BarForm::Islands)]).unwrap();
        let (committed, dropped) = reloaded(
            session.changed_on_disk(Some(b"[look]\r\nbroken\r\n".to_vec()), &mut Vec::new()),
        );
        assert_eq!(
            dropped,
            [(
                Edit::Form(BarForm::Islands),
                EditRefused::SectionFaulted { header_line: 1 }
            )]
        );
        assert!(committed.snapshot.is_none());
    }

    #[test]
    fn hexways_own_write_reloads_nothing_whichever_report_comes_first() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        let snapshot = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        assert!(matches!(
            session.changed_on_disk(Some(snapshot.bytes.clone()), &mut Vec::new()),
            DiskChange::OwnWrite
        ));
        session.saved(snapshot.revision, snapshot.bytes.clone());
        assert!(matches!(
            session.changed_on_disk(Some(snapshot.bytes), &mut Vec::new()),
            DiskChange::Unchanged
        ));
    }

    #[test]
    fn saving_an_old_revision_keeps_newer_unsaved_edits() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        let first = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        session.commit(&[Edit::Preset(LookPreset::Dock)]).unwrap();
        session.saved(first.revision, first.bytes.clone());
        let (committed, _) = reloaded(session.changed_on_disk(
            Some(b"[look]\r\nform = islands\r\n; hand\r\n".to_vec()),
            &mut Vec::new(),
        ));
        let lines = committed.snapshot.unwrap().lines;
        assert!(lines.contains(&"preset = dock".to_owned()));
    }

    #[test]
    fn a_save_overtaken_by_a_reload_keeps_the_newer_baseline() {
        let mut session = loaded(b"[look]\r\nform = docked\r\n");
        let first = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        let hand_edit = b"[look]\r\nform = docked\r\n; hand\r\n".to_vec();
        reloaded(session.changed_on_disk(Some(hand_edit.clone()), &mut Vec::new()));
        session.saved(first.revision, first.bytes);
        assert!(matches!(
            session.changed_on_disk(Some(hand_edit), &mut Vec::new()),
            DiskChange::Unchanged
        ));
    }
}
