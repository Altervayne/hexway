//! Setup's hands on this PC: the program files through `Staging`, the
//! running Hexways through their hosts, the settings' save point, the record
//! beside the program, the Start menu entry, the Installed apps entry, Start
//! with Windows, and starting Hexway. Each keeps what its undo needs. Paths
//! are the known install and Start menu folders joined with fixed names.

// -- Std Imports --
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use super::facts::SetupFacts;
use super::payload::PayloadProgram;
use super::quitting::{any_running, quit_running};
use super::staging::Staging;
use super::sign_in::SignIn;
use super::steps::{Answer, QuitAnswer, SetupHands, StageFailure, SwapFailure};
use super::work::WorkLink;
use crate::app::takeover::{settle_record, unix_now};
use crate::config::{
    HEXWAY_PROGRAM, HEXWAY_SHORTCUT, INSTALL_RECORD_FILE_NAME, INSTALL_RECORD_SCHEMA, InstallRecord, ProgramRecord,
    SETTINGS_SCHEMA, VersionChange, apps_entry_values, default_settings_paths, pin_before_version_change,
    save_install_record,
};
use crate::platform::{
    APPS_ENTRY_KEY, AppsEntrySnapshot, SIGN_IN_APPROVED, SIGN_IN_RUN, StartRefused, program_command,
    restore_apps_entry, snapshot_apps_entry, start_menu_programs_folder, start_program, write_apps_entry,
    write_run_value, write_shortcut,
};
use crate::ui::{FinishProblem, NotOpened, ProgressStep, RunFailure};

/// The name of the copy an uninstaller leaves in `%TEMP%`, before its id.
const UNINSTALL_LEFTOVER: &str = "hexway-uninstall-";

/// Setup's hands, with what each undo needs.
pub(super) struct SystemHands {
    pub(super) payload: &'static PayloadProgram,
    pub(super) facts: SetupFacts,
    pub(super) link: WorkLink,
    /// The language the person chose in Setup, when Windows shows another.
    pub(super) language: Option<String>,
    staging: Staging,
    had_old: bool,
    /// `install.ini` as it was before this run wrote it: its bytes, or none.
    record_before: Option<Option<Vec<u8>>>,
    shortcut_was_there: bool,
    /// The Installed apps entry as it was before this run wrote it.
    apps_entry_before: Option<AppsEntrySnapshot>,
}

impl SystemHands {
    pub(super) fn new(payload: &'static PayloadProgram, facts: SetupFacts, link: WorkLink, language: Option<String>) -> Self {
        let staging = Staging::new(facts.folder.clone());
        SystemHands {
            payload,
            facts,
            link,
            language,
            staging,
            had_old: false,
            record_before: None,
            shortcut_was_there: false,
            apps_entry_before: None,
        }
    }

    fn program(&self) -> PathBuf {
        self.facts.folder.join(HEXWAY_PROGRAM)
    }

    fn record_path(&self) -> PathBuf {
        self.facts.folder.join(INSTALL_RECORD_FILE_NAME)
    }

    fn shortcut(&self) -> Option<PathBuf> {
        Some(start_menu_programs_folder()?.join(HEXWAY_SHORTCUT))
    }

    /// The record this run writes: under way, the old and new files listed
    /// together, or done, exact.
    fn record(&self, under_way: bool) -> InstallRecord {
        let old = self.facts.record.clone().unwrap_or_default();
        let now = unix_now();
        let mut files: Vec<String> = old.programs.iter().flat_map(|program| program.files.clone()).collect();
        if !under_way || !files.iter().any(|name| name.eq_ignore_ascii_case(HEXWAY_PROGRAM)) {
            files = vec![HEXWAY_PROGRAM.to_owned()];
        }
        let fresh = self.facts.flow == crate::ui::InstallerFlow::Install;
        InstallRecord {
            schema: INSTALL_RECORD_SCHEMA,
            version: if under_way { old.version.clone() } else { self.payload.version.to_owned() },
            installed_at: old.installed_at.filter(|_| !fresh).or(Some(now)),
            updated_at: Some(now),
            installing: under_way.then(|| self.payload.version.to_owned()),
            language: if fresh { self.language.clone() } else { old.language.clone() },
            programs: vec![ProgramRecord {
                token: "hexway".to_owned(),
                version: self.payload.version.to_owned(),
                settings_schema: SETTINGS_SCHEMA,
                files,
                shortcut: Some(HEXWAY_SHORTCUT.to_owned()),
                sha256: self.payload.sha256.to_owned(),
            }],
        }
    }
}

impl SetupHands for SystemHands {
    fn report(&mut self, step: ProgressStep) {
        self.link.say(|work| {
            work.step = Some(step);
            work.fraction = 0.0;
        });
    }

    fn cancelled(&self) -> bool {
        self.link.stopped()
    }

    fn wait_while_asked(&mut self) {
        self.link.wait_while_asked();
    }

    fn ask(&mut self, failure: RunFailure) -> Answer {
        self.link.ask(failure)
    }

    fn repair_leftovers(&mut self) {
        self.staging.repair();
        sweep_uninstall_leftovers();
    }

    fn has_room(&self) -> bool {
        let mut shown = self.facts.shown.clone();
        super::facts::check_space(&mut shown, &self.facts.folder);
        !shown.space_short
    }

    fn stage(&mut self) -> Result<(), StageFailure> {
        let link = &self.link;
        let mut shown_at = 0.0;
        let mut progress = |fraction: f32| {
            if fraction - shown_at >= 0.05 || fraction >= 1.0 {
                shown_at = fraction;
                link.say(|work| work.fraction = fraction);
            }
        };
        self.staging.stage(self.payload.bytes, self.payload.sha256, &mut progress, &|| link.stopped())
    }

    fn unstage(&mut self) {
        self.staging.unstage();
    }

    fn finds_running(&mut self) -> bool {
        any_running()
    }

    fn quit_hexways(&mut self, end: bool) -> QuitAnswer {
        quit_running(&self.link, end, &mut self.facts.running_programs)
    }

    fn settle_taskbar(&mut self) {
        let _ = settle_record();
    }

    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        let Some(paths) = default_settings_paths() else {
            return Ok(());
        };
        pin_before_version_change(&paths, change, SystemTime::now()).map(|_| ()).map_err(|error| error.to_string())
    }

    fn reopen_old(&mut self) {
        let mut programs = self.facts.running_programs.clone();
        programs.dedup_by(|first, second| first.as_os_str().eq_ignore_ascii_case(second.as_os_str()));
        for program in programs {
            let folder = program.parent().map(PathBuf::from).unwrap_or_default();
            if let Err(refused) = start_program(&program, &folder) {
                eprintln!("hexway: the Hexway that quit did not open again: {refused:?}");
            }
        }
    }

    fn mark_installing(&mut self) -> Result<(), String> {
        let path = self.record_path();
        self.record_before = Some(std::fs::read(&path).ok());
        save_install_record(&path, &self.record(true))
    }

    fn restore_record(&mut self) {
        let path = self.record_path();
        match self.record_before.take() {
            Some(Some(bytes)) => {
                let _ = std::fs::write(&path, bytes);
            }
            Some(None) => {
                let _ = std::fs::remove_file(&path);
            }
            None => {}
        }
    }

    fn swap(&mut self) -> Result<(), SwapFailure> {
        self.had_old = self.staging.swap()?;
        Ok(())
    }

    fn unswap(&mut self) {
        self.staging.unswap(self.had_old);
    }

    fn write_shortcut(&mut self) -> Result<(), String> {
        let Some(link) = self.shortcut() else {
            eprintln!("hexway: Windows names no Start menu folder, so Hexway gets no entry there");
            return Err(String::new());
        };
        self.shortcut_was_there = link.exists();
        write_shortcut(&link, &self.program(), &self.facts.folder, "Hexway")
    }

    fn unwrite_shortcut(&mut self) {
        if let Some(link) = self.shortcut().filter(|_| !self.shortcut_was_there) {
            let _ = std::fs::remove_file(link);
        }
    }

    fn finish_record(&mut self) -> Result<(), String> {
        save_install_record(&self.record_path(), &self.record(false))
    }

    fn write_apps_entry(&mut self) -> Result<(), String> {
        let record = self.record(false);
        let taken = self.payload.bytes.len() as u64
            + std::fs::metadata(self.record_path()).map_or(0, |metadata| metadata.len());
        let values = apps_entry_values(&self.facts.folder, &record, taken);
        self.apps_entry_before = Some(snapshot_apps_entry(APPS_ENTRY_KEY).map_err(|error| error.to_string())?);
        write_apps_entry(APPS_ENTRY_KEY, &values).map_err(|error| error.to_string())
    }

    fn unwrite_apps_entry(&mut self) {
        let Some(before) = self.apps_entry_before.take() else {
            return;
        };
        if let Err(error) = restore_apps_entry(APPS_ENTRY_KEY, &before) {
            eprintln!("hexway: the Installed apps entry was not put back: {error}");
        }
    }

    fn set_sign_in(&mut self, sign_in: SignIn) {
        let written = match sign_in {
            SignIn::Leave => Ok(()),
            SignIn::Point => write_run_value(SIGN_IN_RUN, Some(&program_command(&self.program()))),
            SignIn::Remove => {
                write_run_value(SIGN_IN_APPROVED, None).and_then(|()| write_run_value(SIGN_IN_RUN, None))
            }
        };
        if let Err(error) = written {
            eprintln!("hexway: Start with Windows was not changed: {error}");
        }
    }

    fn start_new(&mut self) -> Result<(), FinishProblem> {
        start_program(&self.program(), &self.facts.folder).map(|_| ()).map_err(finish_problem)
    }

    fn clean_up(&mut self) {
        self.staging.clean_previous();
    }
}

/// What a start Windows refused leaves the person to do.
pub(super) fn finish_problem(refused: StartRefused) -> FinishProblem {
    match refused {
        StartRefused::Breakaway => FinishProblem::Breakaway,
        StartRefused::Missing => FinishProblem::NotOpened(NotOpened::Removed),
        StartRefused::Blocked => FinishProblem::NotOpened(NotOpened::Blocked),
    }
}

/// Remove the copies uninstallers left in `%TEMP%`, best effort: one that
/// still runs stays.
fn sweep_uninstall_leftovers() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with(UNINSTALL_LEFTOVER) && name.ends_with(".exe") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
