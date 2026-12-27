//! The two ends of an install in `SystemHands`: the save point and the
//! record before the swap with their undo, the Hexway that opens after it,
//! and the version from before put back whole when the new one does not start,
//! from this run or, for one that never did, from the next.

// -- Std Imports --
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use super::driver::finish_problem;
use super::link_hands::opens;
use super::staging::file_names;
use super::start_watch::wait_for_start;
use super::steps::Opening;
use super::system_hands::SystemHands;
use super::version_skip::skip_version;
use super::way_back::{WayBack, hexway_in, keep_record};
use crate::config::{
    InstallRecord, InstallRecordRead, MODULE_PROGRAMS, VersionChange, default_settings_paths, load_install_record,
    pin_before_version_change, restore_for_schema,
};
use crate::platform::start_program;
use crate::ui::FinishProblem;

impl SystemHands {
    /// Take the settings' save point for a version `change`.
    pub(super) fn pin(&self, change: VersionChange) -> Result<(), String> {
        let Some(paths) = default_settings_paths() else {
            return Ok(());
        };
        let pinned = pin_before_version_change(&paths, change, SystemTime::now()).map(|_| ());
        self.report.checked("hexway: taking the save point before the version change", pinned).map_err(|error| error.to_string())
    }

    /// Open every Hexway that quit for this run, each once.
    pub(super) fn open_what_quit(&self) {
        let mut programs = self.facts.running_programs.clone();
        programs.dedup_by(|first, second| first.as_os_str().eq_ignore_ascii_case(second.as_os_str()));
        for program in programs {
            let folder = program.parent().map(PathBuf::from).unwrap_or_default();
            if let Err(refused) = start_program(&program, &folder) {
                self.report.note(format!("hexway: the Hexway that quit did not open again: {refused:?}"));
            }
        }
    }

    /// Put `install.ini` back as it was before the run.
    pub(super) fn put_record_back(&mut self) {
        // With the new program still in place, the record under way says so
        // to the next run, which finishes the install.
        if self.staging.stuck() {
            self.report.note("hexway: install.ini stays under way: the new program is still in place".to_owned());
            return;
        }
        let path = self.record_path();
        self.before.restore(&path, &self.report);
    }

    /// Open the Hexway in the install folder.
    pub(super) fn open_installed(&mut self) -> Result<(), FinishProblem> {
        let started = start_program(&self.program(), &self.facts.folder);
        let started = started.inspect_err(|refused| self.report.note(format!("hexway: Hexway did not start: {refused:?}")));
        started.map(|process| self.opened = Some(process)).map_err(finish_problem)
    }

    /// Watch the Hexway just opened until it has started or ended.
    pub(super) fn watch_opened(&self) -> Opening {
        let opening = wait_for_start(self.opened, &self.link);
        self.report.note(format!("hexway: the Hexway just opened: {opening:?}"));
        opening
    }

    /// Keep the record from before this run beside the programs it replaced,
    /// unless they are of the same build or an earlier version is kept.
    pub(super) fn keep_old_record(&self) {
        let old = self.facts.record.as_ref().and_then(hexway_in);
        let another = old.is_some_and(|hexway| hexway.sha256 != self.programs.hexway.sha256);
        if let (true, false, Some(bytes)) = (another, self.staging.leaves_kept(), self.before.bytes()) {
            let kept = keep_record(&self.facts.folder, bytes);
            let _ = self.report.checked("hexway: keeping the record of the version before", kept);
        }
    }

    /// Put the version from before back: the one kept for it, or else what
    /// this run replaced. `false` when that did not land, for another try.
    pub(super) fn put_install_back(&mut self) -> bool {
        let done = match WayBack::kept_in(&self.facts.folder) {
            Some(kept) => self.put_kept_back(&kept),
            None => self.undo_install(),
        };
        if let Err(error) = &done {
            self.report.note(format!("hexway: the old program was not put back: {error}"));
        }
        done.is_ok()
    }

    /// Put `kept` back over the installed version: its programs, its record,
    /// then the Installed apps entry and the shortcuts as it had them.
    fn put_kept_back(&mut self, kept: &WayBack) -> Result<(), String> {
        let path = self.record_path();
        let now = match load_install_record(&path) {
            InstallRecordRead::Here { record, .. } => Some(record),
            _ => None,
        };
        kept.put_programs_back(&self.facts.folder, now.as_ref())?;
        self.before.restore_kept(&path, &kept.bytes, &self.report).map_err(|error| error.to_string())?;
        // This run knows the entry only when it is the one that replaced it.
        if self.apps_entry_before.is_some() && !self.staging.leaves_kept() {
            self.put_apps_entry_back();
        } else {
            let sizes = file_names().filter_map(|name| std::fs::metadata(self.facts.folder.join(name)).ok());
            let taken = sizes.map(|file| file.len()).sum();
            let _ = self.list_as(&kept.record, taken);
        }
        self.links.unwrite();
        if let Some(now) = &now {
            self.remove_added_entries(now, &kept.record);
            self.gone_back.get_or_insert((now.version.clone(), kept.settings_schema()));
        }
        Ok(())
    }

    /// Undo what this run did, with no record kept to go by. Nothing more is
    /// touched when the new program could not be taken away.
    fn undo_install(&mut self) -> Result<(), String> {
        self.staging.unswap()?;
        self.put_apps_entry_back();
        self.links.unwrite();
        self.put_record_back();
        self.staging.undo_staging();
        let schema = self.facts.record.as_ref().and_then(hexway_in).map_or(1, |hexway| hexway.settings_schema);
        self.gone_back = Some((self.programs.hexway.version.to_owned(), schema));
        Ok(())
    }

    /// Take away the Start menu entries of the modules `now` lists and `then`
    /// did not, each while it still opens that module's program.
    fn remove_added_entries(&self, now: &InstallRecord, then: &InstallRecord) {
        let Some(place) = &self.outside.links[0] else {
            return;
        };
        for module in MODULE_PROGRAMS.iter().filter(|module| now.lists(module) && !then.lists(module)) {
            let listed = now.programs.iter().filter(|program| program.token == module.token);
            for link in listed.flat_map(|program| &program.shortcuts).map(|name| place.join(name)) {
                if module.file.is_some_and(|file| opens(&link, &self.facts.folder.join(file))) {
                    let _ = std::fs::remove_file(link);
                }
            }
        }
    }

    /// Put the settings' save point from before the version change back when
    /// the version put back cannot read what the new one wrote.
    pub(super) fn restore_settings(&self) {
        let (Some((_, schema)), Some(paths)) = (&self.gone_back, default_settings_paths()) else {
            return;
        };
        let restored = restore_for_schema(&paths, *schema, SystemTime::now());
        match self.report.checked("hexway: putting the settings from before back", restored) {
            Ok(Some(from)) => self.report.note(format!("hexway: the settings are those of {}", from.display())),
            Ok(None) => self.report.note("hexway: the settings stay: the version put back reads them".to_owned()),
            Err(_) => {}
        }
    }

    /// Mark the version just taken away as not to be offered again.
    pub(super) fn note_skipped(&self) {
        if let Some((version, _)) = &self.gone_back {
            let _ = self.report.checked("hexway: noting that this version is not to be offered again", skip_version(version));
        }
    }
}
