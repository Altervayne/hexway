//! `install.ini` written as under way, and the undo that puts it back byte for
//! byte. A run that takes Hexboard away turns its recording off first: one that
//! dies there leaves it listed, and a later Setup, an older one included, may
//! keep it, so its settings must hold no yes from before. When they cannot be
//! changed, the record under way leaves Hexboard out, so nothing lists what may
//! still record; the removal goes on. The undo gives the yes back last.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::module_run::RunPrograms;
use super::module_settle::HexboardPlaces;
use super::setup_report::SetupReport;
use crate::config::{
    HEXBOARD_PROGRAM, HeldConsent, InstallRecord, Module, give_consent_back, hold_consent, save_install_record,
};

/// What the undo of the record under way puts back.
#[derive(Default)]
pub(super) struct BeforeRun {
    /// `install.ini` before this run wrote it: its bytes, or none.
    record: Option<Option<Vec<u8>>>,
    /// Hexboard's settings, and the yes this run turned off in them.
    consent: Option<(PathBuf, HeldConsent)>,
}

impl BeforeRun {
    /// Write `record`, under way, at `path` for the run of `programs`, the
    /// recording of a Hexboard it takes away turned off before.
    pub(super) fn mark(
        &mut self,
        path: &Path,
        mut record: InstallRecord,
        (programs, places): (&RunPrograms, &HexboardPlaces),
        report: &SetupReport,
    ) -> Result<(), String> {
        self.record = Some(report.checked("hexway: reading install.ini", record_bytes(path))?);
        let goes = programs.removed().any(|module| module.module == Module::Hexboard);
        if goes && !self.turn_off(places, report) {
            report.note("hexway: install.ini under way leaves Hexboard out: it may still record".to_owned());
            record.programs.retain(|program| program.token != HEXBOARD_PROGRAM.token);
        }
        let saved = report.checked("hexway: writing install.ini as under way", save_install_record(path, &record));
        if saved.is_err() {
            self.give_back(report);
        }
        saved
    }

    /// The bytes of the record before the run, when it wrote one over it.
    pub(super) fn bytes(&self) -> Option<&[u8]> {
        self.record.as_ref()?.as_deref()
    }

    /// Put `bytes`, the record of a kept version, at `path`, then Hexboard's
    /// yes when this run held it.
    pub(super) fn restore_kept(&mut self, path: &Path, bytes: &[u8], report: &SetupReport) -> std::io::Result<()> {
        put_back(path, Some(bytes.to_vec()))?;
        self.record = None;
        self.give_back(report);
        Ok(())
    }

    /// Put the record at `path` back, then Hexboard's yes.
    pub(super) fn restore(&mut self, path: &Path, report: &SetupReport) {
        let restored = self.record.take().map_or(Ok(()), |before| put_back(path, before));
        if let Err(error) = restored {
            report.note(format!("hexway: install.ini was not put back: {error}"));
            return;
        }
        self.give_back(report);
    }

    /// Turn Hexboard's recording off in its settings; whether it is off.
    fn turn_off(&mut self, places: &HexboardPlaces, report: &SetupReport) -> bool {
        let Some(settings) = &places.settings else {
            return false;
        };
        match report.checked("hexway: turning Hexboard's recording off before it goes", hold_consent(settings)) {
            Ok(held) => {
                self.consent = held.map(|held| (settings.clone(), held));
                true
            }
            Err(_) => false,
        }
    }

    fn give_back(&mut self, report: &SetupReport) {
        if let Some((settings, held)) = self.consent.take() {
            let _ = report.checked("hexway: putting Hexboard's settings back", give_consent_back(&settings, held));
        }
    }
}

/// The bytes of the record at `path`, or none when there is no file. One that
/// is there and cannot be read is an error: taken for none, the undo would
/// delete it.
pub(super) fn record_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Put the record at `path` back as `before`.
pub(super) fn put_back(path: &Path, before: Option<Vec<u8>>) -> std::io::Result<()> {
    match before {
        Some(bytes) => std::fs::write(path, bytes),
        None => std::fs::remove_file(path),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{put_back, record_bytes};
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    #[test]
    fn a_record_comes_back_byte_for_byte_and_one_that_cannot_be_read_is_no_absent_one() {
        let scratch = ScratchFolder::new("record_before");
        let path = scratch.path.join("install.ini");
        assert_eq!(record_bytes(&path), Ok(None));
        std::fs::write(&path, b"[install]\n; mine \xe9\n").expect("scratch");
        let before = record_bytes(&path).expect("read");
        std::fs::write(&path, b"another").expect("scratch");
        put_back(&path, before).expect("put back");
        assert_eq!(std::fs::read(&path).expect("read"), b"[install]\n; mine \xe9\n");
        put_back(&path, None).expect("none before");
        assert!(!path.exists());
        std::fs::create_dir(&path).expect("scratch");
        assert!(record_bytes(&path).is_err(), "there, and not a file that reads");
    }
}
