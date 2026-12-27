//! Setup's hands on this PC: the install folder, checked, made and probed,
//! the program files, Hexway's and each module's, and the licence files, through
//! `Staging` as one set, the running programs through their hosts, the settings'
//! save point, the record beside them, the shortcuts through `RunLinks`, the
//! Installed apps entry, Start with Windows, and starting Hexway. Each keeps
//! what its undo needs and puts each step and failure, in Windows' own
//! words, in the run's report. Paths are the install folder and the places
//! outside it, joined with fixed names.

// -- Std Imports --
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use super::driver::finish_problem;
use super::facts::SetupFacts;
use super::folder_checks::{clear_probe, prepare_folder};
use super::link_plan::LinkPlan;
use super::module_run::{RunPrograms, left_halfway};
use super::module_settle::settle_modules;
use super::outside_places::OutsidePlaces;
use super::payload::download_page;
use super::quitting::{any_running, quit_running};
use super::record_before::BeforeRun;
use super::run_links::RunLinks;
use super::run_record::run_record;
use super::setup_report::SetupReport;
use super::staging::Staging;
use super::sign_in::{SignIn, apply_sign_in};
use super::steps::{Answer, LinksWritten, QuitAnswer, Running, SetupHands, StageFailure, SwapFailure};
use super::work::WorkLink;
use crate::app::install_folder::same_path_text;
use crate::app::start_with_windows::{SignInHands, SystemSignIn};
use crate::app::takeover::{BY_SETUP, settle_record_locked, settle_record_once};
use crate::config::{
    HEXBOARD_PROGRAM, HEXWAY_PROGRAM, INSTALL_RECORD_FILE_NAME, InstallRecord, VersionChange, apps_entry_values, default_settings_paths,
    pin_before_version_change, save_install_record,
};
use crate::platform::{AppsEntrySnapshot, restore_apps_entry, snapshot_apps_entry, start_program, write_apps_entry};
use crate::ui::{FinishProblem, FolderRefusal, InstallerFacts, InstallerFlow, ModulesUndone, ProgressStep, RunFailure};

/// Setup's hands, with what each undo needs.
pub(super) struct SystemHands {
    pub(super) programs: RunPrograms,
    pub(super) facts: SetupFacts,
    pub(super) link: WorkLink,
    /// The language the person chose in Setup, when Windows shows another.
    pub(super) language: Option<String>,
    pub(super) report: SetupReport,
    /// Start with Windows' entries.
    pub(super) sign_in: Box<dyn SignInHands + Send>,
    pub(super) outside: OutsidePlaces,
    staging: Staging,
    links: RunLinks,
    /// The run made the install folder.
    made_folder: bool,
    /// `install.ini` and Hexboard's recording before this run wrote them.
    before: BeforeRun,
    /// The Installed apps entry as it was before this run wrote it.
    apps_entry_before: Option<AppsEntrySnapshot>,
}

impl SystemHands {
    /// The hands of one run of `programs`, which adds to `report`.
    pub(super) fn new(
        programs: RunPrograms,
        facts: SetupFacts,
        link: WorkLink,
        language: Option<String>,
        plan: LinkPlan,
        outside: OutsidePlaces,
        report: SetupReport,
    ) -> Self {
        let staging = Staging::new(facts.folder.clone());
        let links = RunLinks::new(&programs, &facts.folder, plan, outside.links.clone(), facts.record.as_ref(), &report);
        programs.report_lines(facts.flow, &facts.folder).into_iter().for_each(|line| report.note(line));
        SystemHands {
            programs,
            facts,
            link,
            language,
            report,
            sign_in: Box::new(SystemSignIn),
            outside,
            staging,
            links,
            made_folder: false,
            before: BeforeRun::default(),
            apps_entry_before: None,
        }
    }

    fn program(&self) -> PathBuf {
        self.facts.folder.join(HEXWAY_PROGRAM)
    }

    fn record_path(&self) -> PathBuf {
        self.facts.folder.join(INSTALL_RECORD_FILE_NAME)
    }

    /// The record this run writes: under way, the old and new files listed
    /// together, or done, exact.
    fn record(&self, under_way: bool) -> InstallRecord {
        run_record(&self.facts, &self.programs, self.language.clone(), &self.links.recorded(), under_way)
    }
}

impl SetupHands for SystemHands {
    fn report(&mut self, step: ProgressStep) {
        self.report.note(format!("hexway: step {step:?}"));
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

    fn prepare_folder(&mut self) -> Result<(), FolderRefusal> {
        let default = same_path_text(&self.facts.folder, &self.facts.default_folder);
        let made = prepare_folder(&self.facts.folder, &self.facts.places, (self.made_folder, default), &self.report)
            .inspect_err(|refusal| self.report.note(format!("hexway: the install folder is refused: {refusal:?}")))?;
        self.made_folder |= made;
        Ok(())
    }

    fn unprepare_folder(&mut self) {
        // Never recursive: a folder still holding anything stays.
        if std::mem::take(&mut self.made_folder) {
            let _ = std::fs::remove_dir(&self.facts.folder);
        }
    }

    fn repair_leftovers(&mut self) {
        self.staging.repair(self.facts.record.as_ref().is_some_and(InstallRecord::interrupted));
        clear_probe(&self.facts.folder);
        self.outside.sweep_uninstall_leftovers();
    }

    fn has_room(&self) -> bool {
        let mut shown = InstallerFacts { size: self.programs.size(), ..self.facts.shown.clone() };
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
        let placed: Vec<_> = self.programs.files().collect();
        let staged = self.staging.stage(&placed, &mut progress, &|| link.stopped());
        self.report.checked("hexway: staging the new programs", staged).map_err(|error| error.failure)
    }

    fn unstage(&mut self) {
        self.staging.undo_staging();
    }

    fn finds_running(&mut self) -> Running {
        any_running()
    }

    fn quit_hexways(&mut self, end: bool) -> QuitAnswer {
        quit_running(&self.link, end, &mut self.facts.running_programs)
    }

    fn settle_taskbar(&mut self) {
        let _ = settle_record_locked(BY_SETUP);
    }

    fn settle_taskbar_once(&mut self) {
        let _ = settle_record_once(BY_SETUP);
    }

    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        let Some(paths) = default_settings_paths() else {
            return Ok(());
        };
        let pinned = pin_before_version_change(&paths, change, SystemTime::now()).map(|_| ());
        self.report.checked("hexway: taking the save point before the version change", pinned).map_err(|error| error.to_string())
    }

    fn reopen_old(&mut self) {
        let mut programs = self.facts.running_programs.clone();
        programs.dedup_by(|first, second| first.as_os_str().eq_ignore_ascii_case(second.as_os_str()));
        for program in programs {
            let folder = program.parent().map(PathBuf::from).unwrap_or_default();
            if let Err(refused) = start_program(&program, &folder) {
                self.report.note(format!("hexway: the Hexway that quit did not open again: {refused:?}"));
            }
        }
    }

    fn mark_installing(&mut self) -> Result<(), String> {
        let path = self.record_path();
        let record = self.record(true);
        self.before.mark(&path, record, (&self.programs, &self.outside.hexboard), &self.report)
    }

    fn restore_record(&mut self) {
        // With the new program still in place, the record under way says so
        // to the next run, which finishes the install.
        if self.staging.stuck() {
            self.report.note("hexway: install.ini stays under way: the new program is still in place".to_owned());
            return;
        }
        let path = self.record_path();
        self.before.restore(&path, &self.report);
    }

    fn swap(&mut self) -> Result<(), SwapFailure> {
        let (placed, removed) = self.programs.swap_names();
        let swapped = self.staging.swap(&placed, &removed);
        self.report.checked("hexway: putting the new programs in place", swapped).map_err(|error| error.failure)
    }

    fn unswap(&mut self) {
        if let Err(error) = self.staging.unswap() {
            self.report.note(format!("hexway: the old program was not put back: {error}"));
        }
    }

    fn write_shortcuts(&mut self) -> LinksWritten {
        let written = self.links.write();
        self.report.note(format!("hexway: the shortcuts: {written:?}"));
        written
    }

    fn unwrite_shortcuts(&mut self) {
        self.links.unwrite();
    }

    fn finish_record(&mut self) -> Result<(), String> {
        let saved = save_install_record(&self.record_path(), &self.record(false));
        self.report.checked("hexway: writing install.ini", saved)
    }

    fn write_apps_entry(&mut self) -> Result<(), String> {
        let record = self.record(false);
        let taken = self.programs.size() + std::fs::metadata(self.record_path()).map_or(0, |metadata| metadata.len());
        let values = apps_entry_values(&self.facts.folder, &record, taken, download_page());
        let key = self.outside.apps_entry_key.as_str();
        let before = self.report.checked("hexway: reading the Installed apps entry", snapshot_apps_entry(key));
        self.apps_entry_before = Some(before.map_err(|error| error.to_string())?);
        let written = write_apps_entry(key, &values);
        self.report.checked("hexway: writing the Installed apps entry", written).map_err(|error| error.to_string())
    }

    fn unwrite_apps_entry(&mut self) {
        let Some(before) = self.apps_entry_before.take() else {
            return;
        };
        if let Err(error) = restore_apps_entry(&self.outside.apps_entry_key, &before) {
            self.report.note(format!("hexway: the Installed apps entry was not put back: {error}"));
        }
    }

    fn settle_modules(&mut self, hexway_runs: bool) -> ModulesUndone {
        let record = (self.record_path(), self.record(false));
        // An older version's run shows no modules page to say it on.
        let left_out = self.facts.flow == InstallerFlow::Older && left_halfway(self.facts.record.as_ref(), &HEXBOARD_PROGRAM);
        let undone = settle_modules(&self.programs, &self.outside.hexboard, record, hexway_runs, &self.report);
        ModulesUndone { left_out, ..undone }
    }

    fn set_sign_in(&mut self, sign_in: SignIn) {
        let program = self.program();
        if let Some(line) = apply_sign_in(self.sign_in.as_mut(), sign_in, &program) {
            self.report.note(line);
        }
    }

    fn start_new(&mut self) -> Result<(), FinishProblem> {
        let started = start_program(&self.program(), &self.facts.folder);
        let started = started.inspect_err(|refused| self.report.note(format!("hexway: Hexway did not start: {refused:?}")));
        started.map(|_| ()).map_err(finish_problem)
    }

    fn clean_up(&mut self) {
        // The emptied staging folder too: one left behind reads as a run
        // that died.
        self.staging.unstage();
        self.staging.clean_previous();
    }
}
