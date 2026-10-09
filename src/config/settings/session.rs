//! The settings session: the one path every in-app change to `settings.ini`
//! takes, and the one path every change found on disk takes. A commit applies a
//! step of operations to the store, all or none, and hands back a snapshot to
//! save when saving is allowed, with what each operation changed for undo.
//! When the disk changed under the session, the disk wins and the operations
//! not yet saved replay on top, so neither a hand edit nor an in-app click is
//! lost. Hexway's own writes are recognised by their bytes and reload nothing.
//! A pinned save point a step calls for rides on every snapshot until a save
//! lands, so a later snapshot that replaces it in the writer still carries it.

// -- Crate Imports --
use super::edit::EditRefused;
use super::typed_edit::Edit;
use super::operation::{Change, StoreOperation};
use super::pinned_backup::BackupPin;
use super::save::{SaveRefused, SaveSnapshot};
pub use super::session_change::{Committed, DiskChange, KeptContent};
use super::store::{SettingsStore, StoreSource};
use crate::config::diagnostic::Diagnostic;

/// A step that removes this many records or more pins a save point.
const LARGE_DELETE_RECORDS: usize = 10;

// ###########
// # Session #
// ###########

/// The live settings store, its unsaved operations, and what Hexway knows of
/// the file on disk.
pub struct SettingsSession {
    store: SettingsStore,
    /// Operations applied but not yet known to be on disk, with their step's
    /// revision.
    unsaved: Vec<(u64, StoreOperation)>,
    /// The bytes last loaded or written, `None` when there was no file.
    baseline: Option<Vec<u8>>,
    /// Snapshots handed to the writer and not yet reported saved.
    in_flight: Vec<(u64, Vec<u8>)>,
    next_revision: u64,
    /// Pinned save points owed, each with the first revision that called for
    /// it: a save of that revision or a later one takes it.
    pending_pins: Vec<(BackupPin, u64)>,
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
        // A file that loaded empty may be a truncation: the first save keeps
        // the last save point that held anything.
        let pending_pins = if baseline.is_some() && store.is_blank() {
            vec![(BackupPin::BeforeEmpty, 1)]
        } else {
            Vec::new()
        };
        SettingsSession {
            store,
            unsaved: Vec::new(),
            baseline,
            in_flight: Vec::new(),
            next_revision: 1,
            pending_pins,
            backups_available,
            disk_unreadable: false,
            reported_refusals: Vec::new(),
        }
    }

    pub fn store(&self) -> &SettingsStore {
        &self.store
    }

    /// Apply typed look edits as one step.
    pub fn commit(&mut self, edits: &[Edit]) -> Result<Committed, EditRefused> {
        let operations: Vec<StoreOperation> = edits.iter().map(|edit| edit.operation()).collect();
        self.commit_operations(&operations, None)
    }

    /// Apply one step, all of its operations or none, returning what changed
    /// and the snapshot to save when saving is allowed. A refused operation
    /// leaves the store as it was; a step that changed nothing saves nothing.
    /// `pin` is a save point the step calls for; a step that removes many
    /// records calls for one of its own.
    pub fn commit_operations(
        &mut self,
        operations: &[StoreOperation],
        pin: Option<BackupPin>,
    ) -> Result<Committed, EditRefused> {
        if operations.is_empty() {
            return Err(EditRefused::InvalidValue);
        }
        let (store, changes) = self.store.with_operations(operations)?;
        if changes.is_empty() {
            return Ok(Committed::default());
        }
        self.store = store;
        let revision = self.next_revision;
        self.next_revision += 1;
        self.unsaved.extend(
            operations
                .iter()
                .map(|operation| (revision, operation.clone())),
        );
        let removed_records = changes
            .iter()
            .filter(|change| matches!(change, Change::Record { after: None, .. }))
            .count();
        let large = (removed_records >= LARGE_DELETE_RECORDS).then_some(BackupPin::LargeDelete);
        for pin in pin.into_iter().chain(large) {
            self.pending_pins.push((pin, revision));
        }
        let mut committed = self.snapshot(revision);
        committed.changes = changes;
        Ok(committed)
    }

    /// The writer put `bytes` on disk for `revision`: that is the new baseline,
    /// and every operation up to it is saved, with every save point it owed. A
    /// save a reload has already overtaken leaves the baseline alone: the disk
    /// moved past those bytes.
    pub fn saved(&mut self, revision: u64, bytes: Vec<u8>) {
        let handed = (revision, bytes);
        if !self.in_flight.contains(&handed) && self.baseline.as_ref() != Some(&handed.1) {
            return;
        }
        self.baseline = Some(handed.1);
        self.unsaved
            .retain(|(operation_revision, _)| *operation_revision > revision);
        self.in_flight
            .retain(|(snapshot_revision, _)| *snapshot_revision > revision);
        self.pending_pins.retain(|(_, first)| *first > revision);
    }

    /// The file holds `bytes` now (`None`: it was deleted). Hexway's own bytes
    /// change nothing; anything else reloads the store from them and replays
    /// the unsaved operations on top. A deleted file reloads as an empty one,
    /// so only the replayed operations are saved into it, and what it held is
    /// handed back to keep.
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
        // A file that loads blank may be a truncation: what it held is kept,
        // and the unsaved changes are not replayed into it as a fragment of a
        // layout.
        let emptied = bytes.is_none() || store.is_blank();
        if bytes.is_some() && store.is_blank() {
            let emptied = self.unsaved.drain(..);
            dropped_edits
                .extend(emptied.map(|(_, operation)| (operation, EditRefused::FileEmptied)));
        }
        self.unsaved.retain(|(_, operation)| {
            match store.with_operations(std::slice::from_ref(operation)) {
                Ok((replayed, _)) => {
                    store = replayed;
                    true
                }
                Err(refused) => {
                    dropped_edits.push((operation.clone(), refused));
                    false
                }
            }
        });
        let held = self.baseline.take().filter(|_| emptied);
        let kept_content = KeptContent::of(held, bytes.is_none());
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
            kept_content,
            emptied,
        }
    }

    /// The snapshot of the operations not yet known to be on disk, or nothing
    /// when there are none. A save that found the file changed and reloaded
    /// nothing (it was Hexway's own earlier write) leaves later operations
    /// unsaved; this hands them to the writer again.
    pub fn snapshot_unsaved(&mut self) -> Committed {
        match self.unsaved.last() {
            Some((revision, _)) => self.snapshot(*revision),
            None => Committed::default(),
        }
    }

    /// The snapshot of the store as of `revision`, or the refusal to save it.
    /// A store identical to the disk is not written, unless the writer still
    /// holds an older snapshot: then it supersedes that one, so an undo that
    /// lands before the save is never overtaken by the change it undid.
    fn snapshot(&mut self, revision: u64) -> Committed {
        if let Some(refused) = self.save_refusal() {
            let is_new = !self.reported_refusals.contains(&refused);
            if is_new {
                self.reported_refusals.push(refused.clone());
            }
            return Committed {
                refused: is_new.then_some(refused),
                ..Committed::default()
            };
        }
        let bytes = self.store.serialise();
        if self.baseline.as_ref() == Some(&bytes) && self.in_flight.is_empty() {
            self.saved(revision, bytes);
            return Committed::default();
        }
        self.in_flight.push((revision, bytes.clone()));
        let mut pins: Vec<BackupPin> = Vec::new();
        for (pin, _) in &self.pending_pins {
            if !pins.contains(pin) {
                pins.push(*pin);
            }
        }
        Committed {
            snapshot: Some(SaveSnapshot {
                revision,
                bytes,
                lines: self.store.line_texts(),
                baseline: self.baseline.clone(),
                pins,
            }),
            ..Committed::default()
        }
    }

    /// Why this store may not be saved, if it may not.
    pub fn save_refusal(&self) -> Option<SaveRefused> {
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
    use crate::config::settings::edit::EditRefused;
    use crate::config::settings::typed_edit::Edit;
    use crate::config::settings::operation::StoreOperation;
    use crate::config::settings::save::SaveRefused;
    use crate::config::settings::store::{SettingsStore, StoreSource};

    fn loaded(bytes: &[u8]) -> SettingsSession {
        let store = SettingsStore::from_bytes(Some(bytes), &mut Vec::new()).unwrap();
        SettingsSession::new(store, Some(bytes.to_vec()), true)
    }

    fn reloaded(change: DiskChange) -> (Committed, Vec<(StoreOperation, EditRefused)>) {
        match change {
            DiskChange::Reloaded {
                committed,
                dropped_edits,
                ..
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
                Edit::Form(BarForm::Islands).operation(),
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
