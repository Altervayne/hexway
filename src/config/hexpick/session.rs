//! Hexpick's settings as Hexway edits them while it runs: the store, the bytes
//! last read or written, and the operations not yet known to be on disk.
//! A commit applies a step of operations to the store, all or none, and hands
//! back what each changed for undo and a snapshot to save when the file may
//! be saved. A save that finds the file changed under it reloads the store
//! from the disk and replays what was not saved on top, so neither a hand
//! edit nor an in-app change is lost. This is a file of its own: nothing here
//! reads or writes Hexway's `settings.ini`.

// -- Crate Imports --
use super::favourites::Palette;
use super::keys::HexpickSettings;
use super::refused::HexpickRefused;
use super::store::HexpickStore;
use crate::config::hexboard::{Exclusion, HexboardSettings};
use crate::config::hexsnap::HexsnapSettings;
use crate::config::settings::{
    Change, EditRefused, SaveSnapshot, Step, StepDirection, StoreOperation, plan_step_on,
};

/// What committing a step did.
#[derive(Debug, Default)]
pub struct HexpickCommit {
    /// What each operation changed, for undo; empty when nothing changed.
    pub changes: Vec<Change>,
    /// The file to save, when it may be saved and something changed.
    pub snapshot: Option<SaveSnapshot>,
    /// Why nothing is saved: the change still applies until Hexway ends.
    pub refused: Option<HexpickRefused>,
}

/// What the file on disk turned out to be, against what the session knows.
#[derive(Debug)]
pub enum HexpickDisk {
    /// What the session already holds: operations it still owes the file are
    /// handed back by `snapshot_unsaved`.
    Unchanged,
    /// A snapshot this session handed to the writer, landed: the same.
    OwnWrite,
    /// The store was read again from the disk with the unsaved changes
    /// replayed on top, and what is left to save.
    Reloaded(HexpickCommit),
    /// The bytes do not decode: nothing changed.
    Unreadable,
}

/// What a walk of a step did.
#[derive(Debug, Default)]
pub struct HexpickWalk {
    pub commit: HexpickCommit,
    /// How many changes of the step the file no longer holds.
    pub skipped: usize,
}

/// The live store of Hexpick's `settings.ini`.
pub struct HexpickSession {
    store: HexpickStore,
    /// The bytes last loaded or written, `None` when there was no file.
    baseline: Option<Vec<u8>>,
    /// Operations applied and not yet known to be on disk, with their
    /// revision.
    unsaved: Vec<(u64, StoreOperation)>,
    /// Snapshots handed to the writer and not yet reported saved.
    in_flight: Vec<(u64, Vec<u8>)>,
    next_revision: u64,
    /// Whether the file on disk no longer decodes, so it must not be saved
    /// over.
    disk_unreadable: bool,
}

impl HexpickSession {
    pub fn new(store: HexpickStore, baseline: Option<Vec<u8>>) -> HexpickSession {
        HexpickSession {
            store,
            baseline,
            unsaved: Vec::new(),
            in_flight: Vec::new(),
            next_revision: 1,
            disk_unreadable: false,
        }
    }

    #[cfg(test)]
    pub fn store(&self) -> &HexpickStore {
        &self.store
    }

    pub fn settings(&self) -> &HexpickSettings {
        self.store.settings()
    }

    /// Hexsnap's settings; the defaults for any other file.
    pub fn snap_settings(&self) -> &HexsnapSettings {
        self.store.snap_settings()
    }

    /// Hexboard's settings; the defaults for any other file.
    pub fn board_settings(&self) -> &HexboardSettings {
        self.store.board_settings()
    }

    /// Win+V's switch as Hexboard's file has it; `None` while it does not.
    pub fn win_v_chosen(&self) -> Option<bool> {
        self.store.win_v_chosen()
    }

    /// The apps Hexboard's file never keeps.
    pub fn exclusions(&self) -> &[Exclusion] {
        self.store.exclusions()
    }

    pub fn palettes(&self) -> &[Palette] {
        self.store.palettes()
    }

    /// Whether anything applied waits to be saved.
    #[cfg(test)]
    pub fn has_unsaved(&self) -> bool {
        !self.unsaved.is_empty()
    }

    /// The revision of the last change to `subject` not known to be on disk.
    pub fn unsaved_revision(&self, subject: &str) -> Option<u64> {
        self.unsaved.iter().rev().find(|(_, operation)| operation.subject() == subject).map(|(revision, _)| *revision)
    }

    /// Whether a snapshot that holds `revision` was handed over and has no
    /// answer yet, once the saves up to `given_up` were given up.
    pub fn awaits_writer(&self, revision: u64, given_up: Option<u64>) -> bool {
        self.in_flight.iter().any(|(handed, _)| *handed >= revision && Some(*handed) > given_up)
    }

    /// Apply one step, all of its operations or none. A step that changes
    /// nothing saves nothing.
    pub fn commit(&mut self, operations: &[StoreOperation]) -> Result<HexpickCommit, EditRefused> {
        if operations.is_empty() {
            return Err(EditRefused::InvalidValue);
        }
        let (store, changes) = self.store.with_changes(operations)?;
        if changes.is_empty() {
            return Ok(HexpickCommit::default());
        }
        self.store = store;
        let revision = self.next_revision;
        self.next_revision += 1;
        self.unsaved.extend(operations.iter().map(|operation| (revision, operation.clone())));
        let mut commit = self.snapshot(revision);
        commit.changes = changes;
        Ok(commit)
    }

    /// Walk `step` back or forward against the file as it is now, change by
    /// change; a change the file no longer holds as the step left it is
    /// skipped and counted.
    pub fn walk<Label>(&mut self, step: &Step<Label>, direction: StepDirection) -> Result<HexpickWalk, EditRefused> {
        let plan = plan_step_on(step, self.store.editor(), direction);
        let commit = if plan.operations.is_empty() {
            HexpickCommit::default()
        } else {
            self.commit(&plan.operations)?
        };
        Ok(HexpickWalk { commit, skipped: plan.skipped })
    }

    /// The writer put `bytes` on disk for `revision`: they are the baseline
    /// now, and every operation up to that revision is saved. A save a reload
    /// has overtaken leaves the baseline alone.
    pub fn saved(&mut self, revision: u64, bytes: Vec<u8>) {
        let handed = (revision, bytes);
        if !self.in_flight.contains(&handed) && self.baseline.as_ref() != Some(&handed.1) {
            return;
        }
        self.baseline = Some(handed.1);
        self.unsaved.retain(|(unsaved, _)| *unsaved > revision);
        self.in_flight.retain(|(handed, _)| *handed > revision);
    }

    /// The snapshot of the operations not yet known to be on disk, or nothing
    /// when there are none. A save that found the file changed and reloaded
    /// nothing (it was this session's own earlier write) leaves later
    /// operations unsaved; this hands them to the writer again.
    pub fn snapshot_unsaved(&mut self) -> HexpickCommit {
        match self.unsaved.last() {
            Some((revision, _)) => self.snapshot(*revision),
            None => HexpickCommit::default(),
        }
    }

    /// Whether the file on disk did not decode when last read, so a new look
    /// at it may find it mended.
    pub fn is_unreadable(&self) -> bool {
        self.disk_unreadable
    }

    /// Whether the file is not saved to because it has no header of its own.
    pub fn lost_header(&self) -> bool {
        matches!(self.save_refusal(), Some(HexpickRefused::MissingHeader))
    }

    /// Why this session may not save: the store's own refusal, or a file on
    /// disk that does not decode, which is never saved over.
    fn save_refusal(&self) -> Option<HexpickRefused> {
        if self.disk_unreadable {
            return Some(HexpickRefused::FailedToLoad);
        }
        self.store.save_refusal()
    }

    /// The file holds `bytes` now (`None`: it is gone). What this session
    /// wrote itself changes nothing; anything else reloads the store from
    /// them with the unsaved operations replayed on top, and a snapshot of
    /// that when there is something to save. Bytes that do not decode change
    /// nothing.
    pub fn changed_on_disk(&mut self, bytes: Option<Vec<u8>>) -> HexpickDisk {
        if bytes == self.baseline {
            return HexpickDisk::Unchanged;
        }
        let own_write = bytes
            .as_ref()
            .and_then(|bytes| self.in_flight.iter().find(|(_, handed)| handed == bytes).map(|(revision, _)| *revision));
        if let (Some(revision), Some(bytes)) = (own_write, &bytes) {
            self.saved(revision, bytes.clone());
            return HexpickDisk::OwnWrite;
        }
        let Ok(mut store) = HexpickStore::from_bytes(self.store.file(), bytes.as_deref(), &mut Vec::new()) else {
            self.baseline = bytes;
            self.in_flight.clear();
            self.disk_unreadable = true;
            return HexpickDisk::Unreadable;
        };
        self.disk_unreadable = false;
        let mut replayed = Vec::new();
        for (revision, operation) in std::mem::take(&mut self.unsaved) {
            // An operation the new file refuses is dropped: its target is gone.
            if let Ok((next, changes)) = store.with_changes(std::slice::from_ref(&operation)) {
                if !changes.is_empty() {
                    store = next;
                    replayed.push((revision, operation));
                }
            }
        }
        self.store = store;
        self.baseline = bytes;
        self.in_flight.clear();
        self.unsaved = replayed;
        HexpickDisk::Reloaded(self.snapshot_unsaved())
    }

    /// A snapshot of the store as of `revision`, when it may be saved. A
    /// store identical to the disk is not written unless the writer still
    /// holds an older snapshot, which this one then supersedes.
    fn snapshot(&mut self, revision: u64) -> HexpickCommit {
        if let Some(refused) = self.save_refusal() {
            return HexpickCommit { refused: Some(refused), ..HexpickCommit::default() };
        }
        let snapshot = self.store.snapshot(self.baseline.clone(), revision);
        if self.baseline.as_ref() == Some(&snapshot.bytes) && self.in_flight.is_empty() {
            self.saved(revision, snapshot.bytes);
            return HexpickCommit::default();
        }
        self.in_flight.push((revision, snapshot.bytes.clone()));
        HexpickCommit { snapshot: Some(snapshot), ..HexpickCommit::default() }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexpickCommit, HexpickDisk, HexpickSession};
    use crate::config::HexColour;
    use crate::config::hexpick::favourites::favourite_operations;
    use crate::config::hexpick::keys::HexpickKey;
    use crate::config::hexpick::side_file::HEXPICK_FILE;
    use crate::config::hexpick::store::HexpickStore;
    use crate::config::settings::{Step, StepDirection, StoreSource};

    fn session(text: Option<&str>) -> HexpickSession {
        let bytes = text.map(|text| text.as_bytes().to_vec());
        let store = HexpickStore::from_bytes(HEXPICK_FILE, bytes.as_deref(), &mut Vec::new()).expect("decodes");
        HexpickSession::new(store, bytes)
    }

    fn lines(commit: &HexpickCommit) -> String {
        let snapshot = commit.snapshot.as_ref().expect("a snapshot");
        String::from_utf8(snapshot.bytes.clone()).expect("text")
    }

    fn orange() -> HexColour {
        HexColour { red: 0xF2, green: 0x8C, blue: 0x28 }
    }

    #[test]
    fn a_commit_changes_the_store_and_hands_back_the_file_with_its_changes() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 4\r\n"));
        let commit = session.commit(&[HexpickKey::CopyFormat.operation("rgb")]).expect("applies");
        assert_eq!(commit.changes.len(), 1);
        assert!(lines(&commit).contains("copy_format = rgb"));
        assert!(session.has_unsaved());
        assert_eq!(session.settings().picker.zoom, 4);
        let same = session.commit(&[HexpickKey::CopyFormat.operation("rgb")]).expect("applies");
        assert!(same.changes.is_empty() && same.snapshot.is_none(), "a step that changes nothing saves nothing");
    }

    #[test]
    fn a_file_that_may_not_be_saved_still_applies_and_says_why() {
        let mut session = session(Some("[picker]\r\nzoom = 4\r\n"));
        let commit = session.commit(&[HexpickKey::Zoom.operation("8")]).expect("applies");
        assert!(commit.snapshot.is_none() && commit.refused.is_some());
        assert_eq!(session.settings().picker.zoom, 8, "live until Hexway ends");
        assert_eq!(session.store().source(), StoreSource::Loaded);
    }

    #[test]
    fn undo_walks_back_only_what_the_step_left_and_redo_forward() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n"));
        let commit = session.commit(&[HexpickKey::RulerUnit.operation("dip")]).expect("applies");
        let step = Step { label: "unit", changes: commit.changes };
        let undone = session.walk(&step, StepDirection::Undo).expect("walks");
        assert_eq!(undone.skipped, 0);
        assert_eq!(session.settings().ruler.unit.token(), "px");
        let redone = session.walk(&step, StepDirection::Redo).expect("walks");
        assert_eq!(redone.commit.changes.len(), 1);
        assert_eq!(session.settings().ruler.unit.token(), "dip");
        session.commit(&[HexpickKey::RulerUnit.operation("px")]).expect("applies");
        let skipped = session.walk(&step, StepDirection::Undo).expect("walks");
        assert_eq!(skipped.skipped, 1, "changed since: never clobbered");
        assert_eq!(session.settings().ruler.unit.token(), "px");
    }

    #[test]
    fn a_save_lands_as_the_baseline_and_a_hand_edit_reloads_with_the_unsaved_replayed() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n"));
        let first = session.commit(&[HexpickKey::Snap.operation("false")]).expect("applies");
        let saved = first.snapshot.expect("a snapshot");
        session.saved(saved.revision, saved.bytes.clone());
        assert!(!session.has_unsaved());
        assert!(matches!(session.changed_on_disk(Some(saved.bytes)), HexpickDisk::Unchanged), "its own write");
        session.commit(&[HexpickKey::CopyFormat.operation("hsl")]).expect("applies");
        let by_hand = b"[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n".to_vec();
        let HexpickDisk::Reloaded(commit) = session.changed_on_disk(Some(by_hand)) else {
            panic!("reloaded");
        };
        assert_eq!(session.settings().picker.zoom, 12, "the disk wins");
        assert_eq!(session.settings().picker.copy_format.token(), "hsl", "the unsaved change replays");
        assert!(lines(&commit).contains("zoom = 12") && lines(&commit).contains("copy_format = hsl"));
        let broken = session.changed_on_disk(Some(vec![0xFF, 0xFE, 0x00, 0x00]));
        assert!(matches!(broken, HexpickDisk::Unreadable), "undecodable changes nothing");
        assert_eq!(session.settings().picker.zoom, 12);
    }

    #[test]
    fn a_change_made_while_an_earlier_save_is_in_flight_is_handed_back_when_that_save_reports_a_changed_file() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n"));
        let first = session.commit(&[HexpickKey::Snap.operation("false")]).expect("applies").snapshot.expect("r1");
        let second = session.commit(&[HexpickKey::CopyFormat.operation("rgb")]).expect("applies").snapshot.expect("r2");
        assert_eq!(second.baseline, first.baseline, "r2 was cut from the stale baseline");
        session.saved(first.revision, first.bytes.clone());
        let disk = session.changed_on_disk(Some(first.bytes.clone()));
        assert!(matches!(disk, HexpickDisk::Unchanged | HexpickDisk::OwnWrite));
        let again = session.snapshot_unsaved().snapshot.expect("r2 is owed to the file");
        assert!(String::from_utf8(again.bytes).unwrap().contains("copy_format = rgb"));
        assert_eq!(again.baseline.as_deref(), Some(&first.bytes[..]));
    }

    #[test]
    fn a_file_that_stops_decoding_is_never_saved_over_and_says_so_on_every_edit() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n"));
        let broken = session.changed_on_disk(Some(vec![0xFF, 0xFE, 0x00, 0x00]));
        assert!(matches!(broken, HexpickDisk::Unreadable));
        let edit = session.commit(&[HexpickKey::Snap.operation("false")]).expect("applies live");
        assert!(edit.snapshot.is_none() && edit.refused.is_some(), "not saved, and said");
        let again = session.commit(&[HexpickKey::Snap.operation("true")]).expect("applies live");
        assert!(again.refused.is_some());
    }

    #[test]
    fn a_file_mended_by_hand_reads_again_and_the_next_commit_saves_with_the_edits_made_meanwhile() {
        let mut session = session(Some("[hexpick]\r\nschema = 1\r\n"));
        session.changed_on_disk(Some(vec![0xFF, 0xFE, 0x00, 0x00]));
        assert!(session.is_unreadable());
        session.commit(&[HexpickKey::Snap.operation("false")]).expect("applies live");
        let mended = b"[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n".to_vec();
        assert!(matches!(session.changed_on_disk(Some(mended)), HexpickDisk::Reloaded(_)));
        assert!(!session.is_unreadable());
        let next = session.commit(&[HexpickKey::CopyFormat.operation("hsl")]).expect("applies");
        let written = String::from_utf8(next.snapshot.expect("it saves now").bytes).unwrap();
        assert!(written.contains("zoom = 12") && written.contains("copy_format = hsl") && written.contains("snap = false"));
    }

    #[test]
    fn the_first_star_makes_the_palette_real_and_the_second_star_on_it_takes_it_away() {
        let mut session = session(None);
        assert!(session.palettes().is_empty());
        let operations = favourite_operations(session.palettes(), orange());
        let commit = session.commit(&operations).expect("applies");
        let written = lines(&commit);
        assert!(written.contains("[hexpick]\r\nschema = 1"), "{written:?}");
        assert!(written.contains("[palette.favourites]") && written.contains("[swatch.favourites.f28c28]"), "{written:?}");
        assert!(written.contains("color = #F28C28"));
        assert_eq!(session.palettes()[0].swatches.len(), 1);
        let other = HexColour { red: 0x3C, green: 0xC4, blue: 0xD8 };
        session.commit(&favourite_operations(session.palettes(), other)).expect("applies");
        let colours: Vec<String> =
            session.palettes()[0].swatches.iter().map(|swatch| swatch.colour.canonical_text()).collect();
        assert_eq!(colours, ["#F28C28", "#3CC4D8"], "starred in order, one palette");
        session.commit(&favourite_operations(session.palettes(), orange())).expect("applies");
        assert_eq!(session.palettes()[0].swatches.len(), 1, "starring again removes it");
    }
}
