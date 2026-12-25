//! Trust kept across the person's own edits, and trust given to a record the
//! person made in an editor. A change made in Hexway (any surface, undo and
//! redo included) that alters what a trusted record runs keeps it trusted at
//! its new fingerprint: on this machine when `trust.ini` trusted it, for the
//! session when "Run once" did. A record no one trusted stays untrusted. A
//! bar pin made from Hexway's own menu, and an item added to the quick ring in
//! Settings, are trusted as they are made. A pin or a tile the healing pointed
//! at its app keeps the trust it had, no more.

// -- Crate Imports --
use super::super::AppState;
use crate::app::windows::pin_heal::{TrustEntry, carried_entries};
use crate::config::{StartRecords, carried_trust, made_routine_trust, trust_fingerprints};

impl AppState {
    /// Carry trust from `before`, the records just before a change Hexway
    /// made, to the records now.
    pub(in crate::app::state) fn carry_trust(&mut self, before: &StartRecords) {
        let after = self.settings.session.store().start();
        let saved = carried_trust(before, after, &|record, fingerprint| {
            self.runs.trust.trusts(record, fingerprint)
        });
        let session = carried_trust(before, after, &|record, fingerprint| {
            self.runs.session_trust.trusts(record, fingerprint)
        });
        for (record, fingerprint) in &session {
            self.runs.session_trust.trust(record, fingerprint);
        }
        self.save_trusted(saved);
    }

    /// Hand command `command`'s verdict, as it stood in `before`, to the
    /// routine `routine` "Make it a routine" just made of it.
    pub(in crate::app::state) fn carry_made_routine(
        &mut self,
        before: &StartRecords,
        command: &str,
        routine: &str,
    ) {
        let after = self.settings.session.store().start();
        let Some((verdict, made)) = made_routine_trust(before, after, command, routine) else {
            return;
        };
        let Some((from, previous)) = verdict else {
            // The command never asked: neither does the routine that runs it.
            self.save_trusted(vec![made]);
            return;
        };
        if self.runs.session_trust.trusts(&from, &previous) {
            self.runs.session_trust.trust(&made.0, &made.1);
        }
        if self.runs.trust.trusts(&from, &previous) {
            self.save_trusted(vec![made]);
        }
    }

    /// Trust `section`, a record the person just made in an editor, at its
    /// fingerprint now.
    pub(in crate::app::state) fn grant_record_trust(&mut self, section: &str) {
        let granted: Vec<(String, String)> =
            trust_fingerprints(self.settings.session.store().start())
                .into_iter()
                .filter(|(record, _)| record == section)
                .collect();
        self.save_trusted(granted);
    }

    /// Trust a bar pin just made from Hexway's own menu, or an item just added
    /// to the quick ring: `entries` as made (`pin_from_menu`,
    /// `made_ring_trust`).
    pub(in crate::app::state) fn trust_made_pin(&mut self, entries: Vec<(String, String)>) {
        self.save_trusted(entries);
    }

    /// Trust each pin and tile the healing rewrote at its new entry where its
    /// old one was trusted: on this machine, or for the session.
    pub(in crate::app::state) fn carry_healed_trust(&mut self, trust: &[(TrustEntry, TrustEntry)]) {
        let session = carried_entries(trust, &|record, fingerprint| self.runs.session_trust.trusts(record, fingerprint));
        for (record, fingerprint) in &session {
            self.runs.session_trust.trust(record, fingerprint);
        }
        let saved = carried_entries(trust, &|record, fingerprint| self.runs.trust.trusts(record, fingerprint));
        self.save_trusted(saved);
    }

    /// Trust `entries` on this machine, saved to `trust.ini` when it has a
    /// place, else for the session.
    fn save_trusted(&mut self, entries: Vec<(String, String)>) {
        if entries.is_empty() {
            return;
        }
        for (record, fingerprint) in &entries {
            self.runs.trust.trust(record, fingerprint);
        }
        match (&self.runs.trust_path, &self.workers.settings_writer) {
            (Some(path), Some(writer)) => writer.trust(path.clone(), entries),
            _ => eprintln!("hexway: trust.ini has no place to go; trusted for this session"),
        }
    }
}
