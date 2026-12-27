//! The Installed apps entry a run writes, and the one it puts back when the
//! run is undone.

// -- Crate Imports --
use super::payload::download_page;
use super::system_hands::SystemHands;
use crate::config::{InstallRecord, apps_entry_values};
use crate::platform::{restore_apps_entry, snapshot_apps_entry, write_apps_entry};

impl SystemHands {
    /// Write the entry of the finished install, keeping the one before.
    pub(super) fn list_in_installed_apps(&mut self) -> Result<(), String> {
        self.list_as(&self.record(false), self.programs.size())
    }

    /// Write the entry `record` describes, whose files take `files` bytes,
    /// keeping the one before.
    pub(super) fn list_as(&mut self, record: &InstallRecord, files: u64) -> Result<(), String> {
        let taken = files + std::fs::metadata(self.record_path()).map_or(0, |metadata| metadata.len());
        let values = apps_entry_values(&self.facts.folder, record, taken, download_page());
        let key = self.outside.apps_entry_key.as_str();
        let before = self.report.checked("hexway: reading the Installed apps entry", snapshot_apps_entry(key));
        self.apps_entry_before = Some(before.map_err(|error| error.to_string())?);
        let written = write_apps_entry(key, &values);
        self.report.checked("hexway: writing the Installed apps entry", written).map_err(|error| error.to_string())
    }

    /// Put back the entry as it was before this run wrote it.
    pub(super) fn put_apps_entry_back(&mut self) {
        let Some(before) = self.apps_entry_before.take() else {
            return;
        };
        if let Err(error) = restore_apps_entry(&self.outside.apps_entry_key, &before) {
            self.report.note(format!("hexway: the Installed apps entry was not put back: {error}"));
        }
    }
}
