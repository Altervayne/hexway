//! Setup's side of its window: the run started on a worker from the first
//! page, its reports turned into pages, the person's answers to a failure
//! handed back to the waiting worker, a stop asked for, and the end: Finish
//! closes the window first, then opens Hexway when asked, and a start
//! Windows refuses shows on the finish page instead.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

// -- Crate Imports --
use super::facts::{SetupFacts, check_space, read_running};
use super::payload::{PayloadProgram, download_page};
use super::sign_in::sign_in_for;
use super::steps::{Answer, InstallJob, RunEnd, run_install};
use super::system_hands::{SystemHands, finish_problem};
use super::work::{SetupWork, WorkLink, work_of};
use crate::app::installer_window::{InstallerDriver, Reply, open_outside};
use crate::config::HEXWAY_PROGRAM;
use crate::platform::{ComApartment, WorkerPoster, start_program};
use crate::ui::{FinishCase, InstallerAction, InstallerFlow, InstallerModel, InstallerPage, RunProgress};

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
    work: Arc<Mutex<SetupWork>>,
    stop: Arc<AtomicBool>,
    asked: Arc<AtomicBool>,
    answers: Option<Sender<Answer>>,
    worker: Option<JoinHandle<()>>,
    job: Option<InstallJob>,
}

impl SetupDriver {
    pub(super) fn new(
        payload: Option<&'static PayloadProgram>,
        facts: SetupFacts,
        model: InstallerModel,
        poster: WorkerPoster,
        windows_language: &'static str,
    ) -> SetupDriver {
        SetupDriver {
            payload,
            facts,
            model,
            poster,
            language: None,
            windows_language,
            work: Arc::new(Mutex::new(SetupWork::default())),
            stop: Arc::new(AtomicBool::new(false)),
            asked: Arc::new(AtomicBool::new(false)),
            answers: None,
            worker: None,
            job: None,
        }
    }

    /// Start the run of the first page's flow.
    fn begin(&mut self, start_with_windows: bool) -> Reply {
        let Some(payload) = self.payload else {
            return Reply::Nothing;
        };
        read_running(&mut self.facts);
        self.model.facts = self.facts.shown.clone();
        let fresh = self.facts.flow == InstallerFlow::Install;
        let sign_in =
            sign_in_for(fresh, self.facts.run_value.is_some(), self.facts.shown.run_other, start_with_windows);
        let job = InstallJob {
            flow: self.facts.flow,
            running: self.facts.shown.running,
            version_change: self.facts.version_change,
            sign_in,
            settings_found: self.facts.settings_found,
        };
        let (sender, receiver) = channel();
        self.answers = Some(sender);
        self.stop.store(false, Ordering::SeqCst);
        *work_of(&self.work) = SetupWork::default();
        let link = WorkLink {
            work: Arc::clone(&self.work),
            poster: self.poster,
            answers: receiver,
            stop: Arc::clone(&self.stop),
            asked: Arc::clone(&self.asked),
        };
        let mut hands = SystemHands::new(payload, self.facts.clone(), link, self.language.clone());
        let worker_job = job.clone();
        let spawned = std::thread::Builder::new().name("setup-work".to_owned()).spawn(move || {
            // The Start menu's link object runs in an apartment.
            let _apartment = ComApartment::enter_multithreaded();
            let end = run_install(&mut hands, &worker_job);
            hands.link.say(|work| work.end = Some(end));
        });
        let steps = job.steps();
        self.job = Some(job);
        match spawned {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                eprintln!("hexway: the install could not start: {error}");
                return Reply::Nothing;
            }
        }
        self.show(progress(steps, 0, 0.0, None))
    }

    fn show(&mut self, page: InstallerPage) -> Reply {
        self.model.page = page;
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
                let case = match &self.model.page {
                    InstallerPage::Finish(case) => *case,
                    _ => FinishCase::default(),
                };
                self.show(InstallerPage::Finish(FinishCase { problem: Some(finish_problem(refused)), ..case }))
            }
        }
    }
}

/// The progress page.
fn progress(steps: Vec<crate::ui::ProgressStep>, index: usize, fraction: f32, failure: Option<crate::ui::RunFailure>) -> InstallerPage {
    let lock_from = steps.iter().position(|step| *step == crate::ui::ProgressStep::StartMenu).unwrap_or(steps.len());
    InstallerPage::Progress(RunProgress { steps, index, fraction, lock_from, failure })
}

impl InstallerDriver for SetupDriver {
    fn act(&mut self, action: InstallerAction) -> Reply {
        let waiting = matches!(&self.model.page, InstallerPage::Progress(run) if run.failure.is_some());
        let running = self.worker.is_some();
        match action {
            InstallerAction::Begin { start_with_windows } => self.begin(start_with_windows),
            InstallerAction::TryAgain if waiting && running => {
                self.answer(Answer::TryAgain);
                Reply::Nothing
            }
            InstallerAction::TryAgain => self.open_and_close(),
            InstallerAction::EndHexway => {
                self.answer(Answer::End);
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
                self.model.facts = self.facts.shown.clone();
                Reply::Show(Box::new(self.model.clone()))
            }
            InstallerAction::OpenDownloadPage => {
                if let Some(page) = download_page() {
                    open_outside(page.to_owned());
                }
                Reply::Nothing
            }
            _ => Reply::Nothing,
        }
    }

    fn on_report(&mut self) -> Reply {
        let work = work_of(&self.work).clone();
        let Some(job) = &self.job else {
            return Reply::Nothing;
        };
        let steps = job.steps();
        match work.end {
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
                let index = work.step.and_then(|step| steps.iter().position(|shown| *shown == step)).unwrap_or(0);
                self.show(progress(steps, index, 0.0, Some(failure)))
            }
            None => {
                let index = work.step.and_then(|step| steps.iter().position(|shown| *shown == step)).unwrap_or(0);
                self.show(progress(steps, index, work.fraction, work.failure))
            }
        }
    }

    fn hold(&mut self, held: bool) {
        self.asked.store(held, Ordering::SeqCst);
    }

    fn language_shown(&mut self, tag: &str) {
        self.language = (tag != self.windows_language).then(|| tag.to_owned());
    }
}

impl Drop for SetupDriver {
    fn drop(&mut self) {
        // A window closed under a run gives up any question it asked and
        // stops at the next step, undoing what it did.
        self.stop.store(true, Ordering::SeqCst);
        self.answers = None;
        self.join();
    }
}
