//! Committing a step: all of its operations or none. A step already applied
//! to weigh it is committed as it was applied, never applied a second time,
//! so a large step costs one pass. Every commit and every reload advances
//! the session's generation, which a plan made against the store compares
//! before it is committed.

// -- Crate Imports --
use super::super::edit::EditRefused;
use super::super::operation::{Change, StoreOperation};
use super::super::pinned_backup::BackupPin;
use super::super::store::SettingsStore;
use super::super::typed_edit::Edit;
use super::{Committed, LARGE_DELETE_RECORDS, SettingsSession};

/// A step's operations applied to a copy of a store, with what each changed,
/// and the session generation it was applied at, when it was the session's.
pub struct Applied {
    store: SettingsStore,
    changes: Vec<Change>,
    generation: Option<u64>,
}

impl Applied {
    /// `operations` applied to a copy of `store`, for weighing: never
    /// committed, since no generation vouches for it.
    pub fn of(
        store: &SettingsStore,
        operations: &[StoreOperation],
    ) -> Result<Applied, EditRefused> {
        let (store, changes) = store.with_operations(operations)?;
        Ok(Applied {
            store,
            changes,
            generation: None,
        })
    }

    /// The store as the step leaves it.
    pub fn store(&self) -> &SettingsStore {
        &self.store
    }
}

impl SettingsSession {
    /// Advances whenever the store changes: a plan made at one generation is
    /// stale at any other.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// `operations` applied to a copy of the store as it is now, to weigh and
    /// then commit as it is while the generation still holds.
    pub fn apply(&self, operations: &[StoreOperation]) -> Result<Applied, EditRefused> {
        let mut applied = Applied::of(&self.store, operations)?;
        applied.generation = Some(self.generation);
        Ok(applied)
    }

    /// Whether `settings.ini` is on disk: loaded from it, or written since.
    pub fn has_file(&self) -> bool {
        self.baseline.is_some()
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
        self.commit_applied(operations, None, pin)
    }

    /// Commit `operations` as `commit_operations` does, taking `applied`, the
    /// same operations already applied to the store as it is now, rather
    /// than applying them again.
    pub fn commit_applied(
        &mut self,
        operations: &[StoreOperation],
        applied: Option<Applied>,
        pin: Option<BackupPin>,
    ) -> Result<Committed, EditRefused> {
        if operations.is_empty() {
            return Err(EditRefused::InvalidValue);
        }
        let applied = match applied {
            Some(applied) => applied,
            None => self.apply(operations)?,
        };
        // A step applied to an older store would overwrite what changed since.
        let fresh = applied.generation == Some(self.generation);
        debug_assert!(
            fresh,
            "a step applied at another generation reached the commit"
        );
        if !fresh {
            return Err(EditRefused::Stale);
        }
        let Applied { store, changes, .. } = applied;
        if changes.is_empty() {
            return Ok(Committed::default());
        }
        self.store = store;
        self.generation += 1;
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
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SettingsSession;
    use crate::config::look::SettingKey;
    use crate::config::settings::operation::StoreOperation;
    use crate::config::settings::store::SettingsStore;

    fn loaded(bytes: &[u8]) -> SettingsSession {
        let store = SettingsStore::from_bytes(Some(bytes), &mut Vec::new()).expect("it reads");
        SettingsSession::new(store, Some(bytes.to_vec()), true)
    }

    #[test]
    fn a_weighed_step_commits_as_applied_and_every_change_advances_the_generation() {
        let mut session = loaded(b"[look]\r\nthickness = 40\r\n");
        let start = session.generation();
        let operations = [StoreOperation::SetKey {
            section: "look".to_owned(),
            key: "thickness".to_owned(),
            value: "32".to_owned(),
        }];
        let applied = session.apply(&operations).expect("it applies");
        session
            .commit_applied(&operations, Some(applied), None)
            .expect("committed");
        let committed = session.generation();
        assert!(committed > start);
        let thickness = session.store().setting_text(SettingKey::Thickness);
        assert_eq!(thickness.as_deref(), Some("32"));
        session.changed_on_disk(
            Some(b"[look]\r\nthickness = 50\r\n".to_vec()),
            &mut Vec::new(),
        );
        assert!(
            session.generation() > committed,
            "a reload makes a plan stale"
        );
    }

    #[test]
    #[cfg_attr(debug_assertions, should_panic(expected = "another generation"))]
    fn a_step_applied_before_another_landed_is_refused() {
        use crate::config::settings::edit::EditRefused;
        let mut session = loaded(
            b"[look]
thickness = 40
",
        );
        let set = |value: &str| {
            [StoreOperation::SetKey {
                section: "look".to_owned(),
                key: "thickness".to_owned(),
                value: value.to_owned(),
            }]
        };
        let stale = session.apply(&set("32")).expect("it applies");
        session
            .commit_operations(&set("36"), None)
            .expect("committed");
        let refused = session.commit_applied(&set("32"), Some(stale), None);
        assert_eq!(refused.err(), Some(EditRefused::Stale));
        let thickness = session.store().setting_text(SettingKey::Thickness);
        assert_eq!(thickness.as_deref(), Some("36"));
    }
}
