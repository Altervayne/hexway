//! Setup's hands on this PC: the install folder, checked, made and probed,
//! the program files, Hexway's and each module's, and the licence files, through
//! `Staging` as one set, the running programs through their hosts, the settings'
//! save point, the record beside them, the shortcuts through `RunLinks`, the
//! Installed apps entry, Start with Windows, and starting Hexway. Each keeps
//! what its undo needs and puts each step and failure, in Windows' own
//! words, in the run's report. Paths are the install folder and the places
//! outside it, joined with fixed names.

// -- Crate Imports --
use super::facts::SetupFacts;
use super::folder_checks::{clear_probe, prepare_folder};
use super::module_run::{RunPrograms, left_halfway};
use super::module_settle::settle_modules;
use super::outside_places::OutsidePlaces;
use super::left_running::left_running;
use super::quitting::{any_running, busy_now, quit_running, wait_for_asked};
use super::record_before::BeforeRun;
use super::run_links::RunLinks;
use super::run_record::Answers;
use super::setup_report::SetupReport;
use super::staging::Staging;
use super::sign_in::{SignIn, apply_sign_in};
use super::steps::{
    Answer, LeftRunning, LinksWritten, Opening, QuitAnswer, Running, SetupHands, StageFailure, SwapFailure,
};
use super::work::WorkLink;
use crate::app::install_folder::same_path_text;
use crate::app::start_with_windows::SignInHands;
use crate::app::takeover::{BY_SETUP, settle_record_locked, settle_record_once};
use crate::config::{
    HEXBOARD_PROGRAM, InstallRecord, VersionChange, save_install_record,
};
use crate::platform::AppsEntrySnapshot;
use crate::ui::{Busy, FinishProblem, FolderRefusal, InstallerFacts, InstallerFlow, ModulesUndone, ProgressStep, RunFailure};

/// Setup's hands, with what each undo needs.
pub(super) struct SystemHands {
    pub(super) programs: RunPrograms,
    pub(super) facts: SetupFacts,
    pub(super) link: WorkLink,
    /// What the person answered on the first page.
    pub(super) answers: Answers,
    pub(super) report: SetupReport,
    /// Start with Windows' entries.
    pub(super) sign_in: Box<dyn SignInHands + Send>,
    pub(super) outside: OutsidePlaces,
    pub(super) staging: Staging,
    pub(super) links: RunLinks,
    /// The run made the install folder.
    pub(super) made_folder: bool,
    /// A Hexway was asked to quit that may still be on its way out.
    pub(super) asked_to_quit: bool,
    /// `install.ini` and Hexboard's recording before this run wrote them.
    pub(super) before: BeforeRun,
    /// The Installed apps entry as it was before this run wrote it.
    pub(super) apps_entry_before: Option<AppsEntrySnapshot>,
    /// The process of the Hexway this run opened.
    pub(super) opened: Option<u32>,
    /// The version a putting back took away, and the settings' schema of the one
    /// it put back.
    pub(super) gone_back: Option<(String, u32)>,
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

    fn forget_stop(&mut self) {
        self.link.forget_stop();
    }

    fn ask(&mut self, failure: RunFailure) -> Answer {
        self.link.ask(failure)
    }

    fn prepare_folder(&mut self) -> Result<(), FolderRefusal> {
        let folder = &self.facts.folder;
        let default = same_path_text(folder, &self.facts.default_folder);
        let made = prepare_folder(folder, &self.facts.places, (self.made_folder, default), &self.report)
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
        quit_running(&self.link, end, &mut self.facts.running_programs, &mut self.asked_to_quit)
    }

    fn wait_for_asked(&mut self) {
        if std::mem::take(&mut self.asked_to_quit) {
            wait_for_asked();
        }
    }

    fn busy(&mut self) -> Option<Busy> {
        busy_now()
    }

    fn left_running(&mut self, patient: bool) -> LeftRunning {
        left_running(&self.facts.folder, patient, &self.report)
    }

    fn settle_taskbar(&mut self) {
        let _ = settle_record_locked(BY_SETUP);
    }

    fn settle_taskbar_once(&mut self) {
        let _ = settle_record_once(BY_SETUP);
    }

    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        self.pin(change)
    }

    fn reopen_old(&mut self) {
        self.open_what_quit();
    }

    fn mark_installing(&mut self) -> Result<(), String> {
        let path = self.record_path();
        let record = self.record(true);
        self.before.mark(&path, record, (&self.programs, &self.outside.hexboard), &self.report)
    }

    fn restore_record(&mut self) {
        self.put_record_back();
    }

    fn swap(&mut self) -> Result<(), SwapFailure> {
        let (placed, removed) = self.programs.swap_names();
        let swapped = self.staging.swap(&placed, &removed);
        self.report.checked("hexway: putting the new programs in place", swapped).map_err(|error| error.failure)?;
        self.keep_old_record();
        Ok(())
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
        self.list_in_installed_apps()
    }

    fn unwrite_apps_entry(&mut self) {
        self.put_apps_entry_back();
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
        self.open_installed()
    }

    fn wait_for_start(&mut self) -> Opening {
        self.watch_opened()
    }

    fn clean_up(&mut self) {
        // The emptied staging folder too: one left behind reads as a run
        // that died.
        self.staging.unstage();
        self.staging.clean_all();
    }

    fn keep_previous(&mut self) {
        self.staging.keep_way_back();
    }

    fn put_old_back(&mut self) -> bool {
        self.put_install_back()
    }

    fn put_settings_back(&mut self) {
        self.restore_settings();
    }

    fn skip_new_version(&mut self) {
        self.note_skipped();
    }
}
