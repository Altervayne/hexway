//! Setup's side of its window: the run started on a worker from the first
//! page, its reports turned into pages, the person's answers to a failure
//! handed back to the waiting worker, a stop asked for, a folder the run
//! refused sent back to the first page with its reason, and the end: Finish
//! closes the window first, then opens Hexway when asked, and a start
//! Windows refuses shows on the finish page instead. Choosing the folder
//! lives in `folder_choice.rs`, starting the run in `run_start.rs`.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

// -- Crate Imports --
use super::facts::{SetupFacts, SetupPlaces, check_space};
use super::licence_page::open_licence;
use super::payload::{PayloadProgram, download_page};
use super::run_start::Boxes;
use super::setup_report::SetupReport;
use super::steps::{Answer, InstallJob, RunEnd};
use super::work::{SetupWork, work_of};
use crate::app::installer_window::{InstallerDriver, Reply, open_outside};
use crate::config::HEXWAY_PROGRAM;
use crate::platform::{StartRefused, WorkerPoster, start_program};
use crate::ui::{
    FinishCase, FinishProblem, FolderRefused, InstallerAction, InstallerFlow, InstallerModel, InstallerPage, NotOpened,
    ProgressStep, RunFailure, RunProgress,
};

/// Setup's driver.
pub(super) struct SetupDriver {
    pub(super) payload: Option<&'static PayloadProgram>,
    pub(super) facts: SetupFacts,
    pub(super) model: InstallerModel,
    pub(super) poster: WorkerPoster,
    /// The language the window shows, when the person chose another than
    /// Windows'.
    pub(super) language: Option<String>,
    pub(super) windows_language: &'static str,
    /// Setup's report, shared with each run's hands.
    pub(super) report: SetupReport,
    pub(super) work: Arc<Mutex<SetupWork>>,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) asked: Arc<AtomicBool>,
    pub(super) closed: Arc<AtomicBool>,
    pub(super) answers: Option<Sender<Answer>>,
    pub(super) worker: Option<JoinHandle<()>>,
    pub(super) job: Option<InstallJob>,
    /// What the window begins with as it opens, with nobody asked.
    pub(super) unasked: Option<InstallerAction>,
}

impl SetupDriver {
    pub(super) fn new(
        payload: Option<&'static PayloadProgram>,
        facts: SetupFacts,
        model: InstallerModel,
        poster: WorkerPoster,
        windows_language: &'static str,
        report: SetupReport,
    ) -> SetupDriver {
        SetupDriver {
            payload,
            facts,
            model,
            poster,
            language: None,
            windows_language,
            report,
            work: Arc::new(Mutex::new(SetupWork::default())),
            stop: Arc::new(AtomicBool::new(false)),
            asked: Arc::new(AtomicBool::new(false)),
            closed: Arc::new(AtomicBool::new(false)),
            answers: None,
            worker: None,
            job: None,
            unasked: None,
        }
    }

    /// Where an install may go, as found before the first page.
    pub(super) fn setting(&self) -> SetupPlaces {
        SetupPlaces { default_folder: self.facts.default_folder.clone(), places: self.facts.places.clone() }
    }

    pub(super) fn show(&mut self, page: InstallerPage) -> Reply {
        self.model.page = page;
        self.model.flow = self.facts.flow;
        self.model.facts = self.facts.shown.clone();
        Reply::Show(Box::new(self.model.clone()))
    }

    fn answer(&self, answer: Answer) {
        if let Some(answers) = &self.answers {
            let _ = answers.send(answer);
        }
    }

    /// Wait for the worker to end, after its last word.
    fn join(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    /// Open the installed Hexway, then close; a start Windows refuses shows
    /// on the finish page.
    fn open_and_close(&mut self) -> Reply {
        let program = self.facts.folder.join(HEXWAY_PROGRAM);
        match start_program(&program, &self.facts.folder) {
            Ok(_) => Reply::Close,
            Err(refused) => {
                self.report.note(format!("hexway: Hexway did not start: {refused:?}"));
                let case = match &self.model.page {
                    InstallerPage::Finish(case) => *case,
                    _ => FinishCase::default(),
                };
                self.show(InstallerPage::Finish(FinishCase { problem: Some(finish_problem(refused)), ..case }))
            }
        }
    }

    /// The run found the folder cannot hold Hexway: a fresh install goes
    /// back to its first page with the reason, anything else stops.
    fn refused(&mut self, refused: crate::ui::FolderRefusal, steps: Vec<ProgressStep>) -> Reply {
        if self.facts.flow != InstallerFlow::Install {
            self.report.note(format!("hexway: the install folder was refused: {refused:?}"));
            return self.show(progress(steps, 0, 0.0, Some(RunFailure::Other)));
        }
        self.facts.shown.refused =
            Some(FolderRefused { refusal: refused, folder: self.facts.shown.folder.clone(), shown: true });
        self.show(InstallerPage::First)
    }
}

/// The progress page; the run can no longer stop from its commit step.
pub(super) fn progress(steps: Vec<ProgressStep>, index: usize, fraction: f32, failure: Option<RunFailure>) -> InstallerPage {
    let lock_from = steps.iter().position(|step| step.commits()).unwrap_or(steps.len());
    InstallerPage::Progress(RunProgress { steps, index, fraction, lock_from, failure })
}

/// Whether an update that ended as `case` has nothing left to say: Hexway runs
/// again, and all of the install is in place.
fn closes_by_itself(case: &FinishCase) -> bool {
    *case == FinishCase { reopened: true, settings_found: case.settings_found, no_start_entry: case.no_start_entry, ..FinishCase::default() }
}

/// What a start Windows refused leaves the person to do.
pub(super) fn finish_problem(refused: StartRefused) -> FinishProblem {
    match refused {
        StartRefused::Breakaway(_) => FinishProblem::Breakaway,
        StartRefused::Missing(_) => FinishProblem::NotOpened(NotOpened::Removed),
        StartRefused::Blocked(_) => FinishProblem::NotOpened(NotOpened::Blocked),
    }
}

impl InstallerDriver for SetupDriver {
    fn act(&mut self, action: InstallerAction) -> Reply {
        let waiting = matches!(&self.model.page, InstallerPage::Progress(run) if run.failure.is_some());
        let running = self.worker.is_some();
        let unreachable = self.model.page == InstallerPage::First && self.facts.shown.unreachable.is_some();
        match action {
            InstallerAction::Begin { start_with_windows, start_menu, desktop, modules, delete_history, look_for_updates } => {
                self.begin(Boxes { start_with_windows, start_menu, desktop, modules, delete_history, look_for_updates })
            }
            InstallerAction::ChangeFolder { title } if !running => self.change_folder(title),
            InstallerAction::DefaultFolder if !running => self.default_folder(),
            InstallerAction::InstallAgain if !running => self.install_again(),
            InstallerAction::TryAgain if unreachable => self.look_again(),
            InstallerAction::TryAgain if waiting && running => {
                self.answer(Answer::TryAgain);
                Reply::Nothing
            }
            InstallerAction::TryAgain => self.open_and_close(),
            // An update never ends Hexway; its page does not offer it either.
            InstallerAction::EndHexway if !self.job.as_ref().is_some_and(|job| job.update) => {
                self.answer(Answer::End);
                Reply::Nothing
            }
            InstallerAction::GoOn if !running => self.show(InstallerPage::First),
            InstallerAction::PutBack if self.model.page == InstallerPage::WayBack => self.begin_way_back(),
            InstallerAction::PutBack if waiting && running => {
                self.answer(Answer::PutBack);
                Reply::Nothing
            }
            InstallerAction::Stop if waiting && running => {
                self.answer(Answer::Stop);
                Reply::Nothing
            }
            InstallerAction::Stop if running => {
                self.stop.store(true, Ordering::SeqCst);
                Reply::Nothing
            }
            InstallerAction::Stop | InstallerAction::Leave => Reply::Close,
            InstallerAction::Finish { open_now: true } => self.open_and_close(),
            InstallerAction::Finish { open_now: false } => Reply::Close,
            InstallerAction::RecheckSpace => {
                check_space(&mut self.facts.shown, &self.facts.folder);
                let page = self.model.page.clone();
                self.show(page)
            }
            InstallerAction::OpenDownloadPage => {
                if let Some(page) = download_page() {
                    let report = self.report.clone();
                    open_outside(page.to_owned(), move |line| report.note(line));
                }
                Reply::Nothing
            }
            InstallerAction::ReadLicence => {
                open_licence(&self.report);
                Reply::Nothing
            }
            InstallerAction::OpenFolder => {
                let report = self.report.clone();
                open_outside(self.facts.folder.display().to_string(), move |line| report.note(line));
                Reply::Nothing
            }
            _ => Reply::Nothing,
        }
    }

    fn opened(&mut self) -> Reply {
        self.unasked.take().map_or(Reply::Nothing, |action| self.act(action))
    }

    fn on_report(&mut self) -> Reply {
        let work = work_of(&self.work).clone();
        let Some(job) = &self.job else {
            return Reply::Nothing;
        };
        let steps = job.steps();
        let index = work.step.and_then(|step| steps.iter().position(|shown| *shown == step)).unwrap_or(0);
        match work.end {
            Some(RunEnd::Finished(case)) if job.update && closes_by_itself(&case) => {
                self.join();
                Reply::Close
            }
            Some(RunEnd::WentBack { opened }) => {
                self.join();
                self.show(progress(steps, index, 0.0, Some(RunFailure::WentBack { opened })))
            }
            Some(RunEnd::Finished(case)) => {
                self.join();
                self.show(InstallerPage::Finish(case))
            }
            Some(RunEnd::Cancelled | RunEnd::Stopped) => {
                self.join();
                Reply::Close
            }
            Some(RunEnd::Failed(failure)) => {
                self.join();
                self.show(progress(steps, index, 0.0, Some(failure)))
            }
            Some(RunEnd::Refused(refused)) => {
                self.join();
                self.job = None;
                self.refused(refused, steps)
            }
            None => self.show(progress(steps, index, work.fraction, work.failure)),
        }
    }

    fn hold(&mut self, held: bool) {
        self.asked.store(held, Ordering::SeqCst);
    }

    fn language_shown(&mut self, tag: &str) {
        self.language = (tag != self.windows_language).then(|| tag.to_owned());
    }

    fn folder_picked(&mut self, picked: Result<Option<std::path::PathBuf>, String>) -> Reply {
        self.take_pick(picked)
    }

    fn note(&mut self, line: String) {
        self.report.note(line);
    }
}

impl Drop for SetupDriver {
    fn drop(&mut self) {
        // A window closed under a run gives up any question it asked and
        // stops at the next step, undoing what it did.
        self.closed.store(true, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
        self.answers = None;
        self.join();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::closes_by_itself;
    use crate::ui::{FinishCase, FinishProblem, LinkMissing, LinksMissing, ModulesUndone};

    #[test]
    fn an_update_closes_by_itself_only_with_hexway_open_and_nothing_to_say() {
        let done = FinishCase { reopened: true, ..FinishCase::default() };
        assert!(closes_by_itself(&done));
        assert!(closes_by_itself(&FinishCase { no_start_entry: true, ..done }), "the person deleted the entry");
        let missing = LinksMissing { start_menu: Some(LinkMissing::Failed), desktop: None };
        let modules = ModulesUndone { not_added: true, ..ModulesUndone::default() };
        let said = [
            FinishCase { reopened: false, ..done },
            FinishCase { problem: Some(FinishProblem::Breakaway), ..done },
            FinishCase { missing, ..done },
            FinishCase { modules, ..done },
        ];
        assert!(!said.iter().any(closes_by_itself), "the page stays and says it");
    }
}
