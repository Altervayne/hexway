//! Hands for the install's order that only record each call and answer as a
//! test tells them, and the two jobs the tests run: an update over a running
//! Hexway, and a fresh install.

// -- Crate Imports --
use super::link_plan::link_plan;
use super::sign_in::SignIn;
use super::steps::{Answer, InstallJob, LinksWritten, QuitAnswer, Running, SetupHands, StageFailure, SwapFailure};
use crate::config::VersionChange;
use crate::ui::{FinishProblem, FolderRefusal, InstallerFlow, LinkMissing, LinksMissing, ModulesUndone, ProgressStep, RunFailure};

/// Hands that record each call and answer as told.
#[derive(Default)]
pub(super) struct Recorder {
    pub(super) calls: Vec<String>,
    pub(super) stage: Vec<Result<(), StageFailure>>,
    pub(super) quits: Vec<QuitAnswer>,
    pub(super) answers: Vec<Answer>,
    pub(super) pin_fails: bool,
    pub(super) swaps: Vec<Result<(), SwapFailure>>,
    /// The desktop shortcut cannot be written.
    pub(super) desktop_fails: bool,
    pub(super) record_fails: bool,
    pub(super) refused: Option<FolderRefusal>,
    pub(super) start: Option<FinishProblem>,
    pub(super) cancelled: bool,
    /// The person's stop lands while the running Hexway quits.
    pub(super) stop_while_quitting: bool,
    pub(super) no_room: bool,
    pub(super) apps_entry_fails: bool,
    /// A Hexway started after the first page.
    pub(super) late_hexway: bool,
    /// A module's program is open as the run begins.
    pub(super) module_open: bool,
    /// What settling the modules could not do.
    pub(super) modules_undone: ModulesUndone,
}

impl Recorder {
    fn note(&mut self, call: impl Into<String>) {
        self.calls.push(call.into());
    }

    pub(super) fn had(&self, call: &str) -> bool {
        self.calls.iter().any(|made| made == call)
    }

    pub(super) fn before(&self, first: &str, then: &str) -> bool {
        let at = |call: &str| self.calls.iter().position(|made| made == call);
        at(first).zip(at(then)).is_some_and(|(first, then)| first < then)
    }
}

impl SetupHands for Recorder {
    fn report(&mut self, step: ProgressStep) {
        self.note(format!("report {step:?}"));
    }
    fn cancelled(&self) -> bool {
        self.cancelled
    }
    fn wait_while_asked(&mut self) {
        self.note("wait");
    }
    fn ask(&mut self, failure: RunFailure) -> Answer {
        self.note(format!("ask {failure:?}"));
        if self.answers.is_empty() { Answer::Stop } else { self.answers.remove(0) }
    }
    fn prepare_folder(&mut self) -> Result<(), FolderRefusal> {
        self.note("prepare");
        self.refused.map_or(Ok(()), Err)
    }
    fn unprepare_folder(&mut self) {
        self.note("unprepare");
    }
    fn repair_leftovers(&mut self) {
        self.note("repair");
    }
    fn has_room(&self) -> bool {
        !self.no_room
    }
    fn stage(&mut self) -> Result<(), StageFailure> {
        self.note("stage");
        if self.stage.is_empty() { Ok(()) } else { self.stage.remove(0) }
    }
    fn unstage(&mut self) {
        self.note("unstage");
    }
    fn finds_running(&mut self) -> Running {
        match (self.late_hexway, self.module_open) {
            (true, _) => Running::Hexway,
            (false, true) => Running::Modules,
            (false, false) => Running::Nothing,
        }
    }
    fn quit_hexways(&mut self, end: bool) -> QuitAnswer {
        self.note(if end { "end" } else { "quit" });
        self.cancelled |= self.stop_while_quitting;
        if self.quits.is_empty() { QuitAnswer::Ended } else { self.quits.remove(0) }
    }
    fn settle_taskbar(&mut self) {
        self.note("settle");
    }
    fn settle_taskbar_once(&mut self) {
        self.note("settle once");
    }
    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        self.note(format!("pin {change:?}"));
        if self.pin_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn reopen_old(&mut self) {
        self.note("reopen old");
    }
    fn mark_installing(&mut self) -> Result<(), String> {
        self.note("mark");
        Ok(())
    }
    fn restore_record(&mut self) {
        self.note("restore record");
    }
    fn swap(&mut self) -> Result<(), SwapFailure> {
        self.note("swap");
        if self.swaps.is_empty() { Ok(()) } else { self.swaps.remove(0) }
    }
    fn unswap(&mut self) {
        self.note("unswap");
    }
    fn write_shortcuts(&mut self) -> LinksWritten {
        self.note("shortcut");
        let desktop = self.desktop_fails.then_some(LinkMissing::Blocked);
        LinksWritten { missing: LinksMissing { start_menu: None, desktop }, start_entry: true }
    }
    fn unwrite_shortcuts(&mut self) {
        self.note("unshortcut");
    }
    fn finish_record(&mut self) -> Result<(), String> {
        self.note("record");
        if self.record_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn write_apps_entry(&mut self) -> Result<(), String> {
        self.note("apps entry");
        if self.apps_entry_fails { Err("refused".to_owned()) } else { Ok(()) }
    }
    fn unwrite_apps_entry(&mut self) {
        self.note("unapps entry");
    }
    fn settle_modules(&mut self, hexway_runs: bool) -> ModulesUndone {
        self.note(if hexway_runs { "settle modules, Hexway runs" } else { "settle modules" });
        self.modules_undone
    }
    fn set_sign_in(&mut self, sign_in: SignIn) {
        self.note(format!("sign in {sign_in:?}"));
    }
    fn start_new(&mut self) -> Result<(), FinishProblem> {
        self.note("start new");
        self.start.map_or(Ok(()), Err)
    }
    fn clean_up(&mut self) {
        self.note("clean up");
    }
}

/// An update over a running Hexway, its Start menu entry recorded.
pub(super) fn update() -> InstallJob {
    InstallJob {
        flow: InstallerFlow::Update,
        running: true,
        version_change: Some(VersionChange::Upgrade),
        sign_in: SignIn::Leave,
        links: link_plan(InstallerFlow::Update, false, false),
        commit: ProgressStep::ShortcutsUpdate,
        settings_found: false,
    }
}

/// A fresh install with both shortcuts and Start with Windows ticked.
pub(super) fn fresh() -> InstallJob {
    InstallJob {
        flow: InstallerFlow::Install,
        running: false,
        version_change: None,
        sign_in: SignIn::Point,
        links: link_plan(InstallerFlow::Install, true, true),
        commit: ProgressStep::Shortcuts,
        settings_found: true,
    }
}
