//! A step on trial: a change that could leave Start out of reach applies at
//! once and waits to be kept. Until it is, every snapshot handed to the
//! writer is the store with that step walked back on a copy, so the file
//! never holds it and a crash keeps everything but it. Its bytes are handed
//! like any other snapshot's, so its save becomes the baseline. A kept step
//! is saved under a revision of its own.

// -- Crate Imports --
use super::super::operation::StoreOperation;
use super::super::save::SaveSnapshot;
use super::{Committed, SettingsSession};

impl SettingsSession {
    /// The snapshot to save while a step is on trial: the store with
    /// `walk_back` applied on a copy. Nothing to save when the file already
    /// holds that, or saving is refused (said by the real snapshots).
    pub fn trial_snapshot(&mut self, walk_back: &[StoreOperation]) -> Committed {
        let Some(&(revision, _)) = self.unsaved.last() else {
            return Committed::default();
        };
        if self.save_refusal().is_some() {
            return Committed::default();
        }
        let Ok((walked, _)) = self.store.with_operations(walk_back) else {
            return Committed::default();
        };
        let bytes = walked.serialise();
        if self.baseline.as_ref() == Some(&bytes) && self.in_flight.is_empty() {
            return Committed::default();
        }
        self.handed(revision, bytes, walked.line_texts())
    }

    /// `bytes` of `revision` as handed to the writer, with every save point
    /// still owed.
    pub(super) fn handed(&mut self, revision: u64, bytes: Vec<u8>, lines: Vec<String>) -> Committed {
        self.in_flight.push((revision, bytes.clone()));
        let mut pins = Vec::new();
        for (pin, _) in &self.pending_pins {
            if !pins.contains(pin) {
                pins.push(*pin);
            }
        }
        Committed {
            snapshot: Some(SaveSnapshot {
                revision,
                bytes,
                lines,
                baseline: self.baseline.clone(),
                pins,
            }),
            ..Committed::default()
        }
    }

    /// The store as it is now, to save under a revision of its own: what a
    /// step kept after its trial saves.
    pub fn snapshot_now(&mut self) -> Committed {
        let revision = self.next_revision;
        self.next_revision += 1;
        self.snapshot(revision)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::settings::{SettingsSession, StoreOperation};
    use crate::config::store_from_text;

    fn set(value: &str) -> StoreOperation {
        StoreOperation::SetKey {
            section: "screens".to_owned(),
            key: "new_screens".to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn a_step_on_trial_never_reaches_the_file_until_it_is_kept() {
        let text = "[screens]\nnew_screens = secondary\n";
        let mut session = SettingsSession::new(
            store_from_text(text),
            Some(text.replace('\n', "\r\n").into_bytes()),
            true,
        );
        let committed = session.commit_operations(&[set("none")], None).expect("commits");
        assert!(committed.snapshot.is_some());
        let trial = session.trial_snapshot(&[set("secondary")]);
        let trial = trial.snapshot.expect("a snapshot");
        let trial_revision = trial.revision;
        let bytes = trial.bytes;
        assert_eq!(String::from_utf8(bytes.clone()).unwrap(), text.replace('\n', "\r\n"));
        session.saved(1, bytes);
        let kept = session.snapshot_now().snapshot.expect("the kept step saves");
        assert!(kept.revision > trial_revision, "a save of its own, after the trial's");
        let again = session.snapshot_now().snapshot.expect("saves again");
        assert!(again.revision > kept.revision);
        assert!(String::from_utf8(kept.bytes).unwrap().contains("new_screens = none"));
    }
}
