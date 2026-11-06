//! `hexway.exe --uninstall` with its window: the first page says what goes
//! and keeps the settings unless the person chooses otherwise; Uninstall
//! runs the steps on a worker, saying each stage, and can no longer be
//! stopped. A Hexway that will not quit leaves everything as it was and
//! offers Try again, End Hexway behind a confirm, and Cancel. The end says
//! the Windows taskbar is back only when it had been hidden and reads as
//! shown, where settings the Recycle Bin refused stay, when auto-hide could
//! not be put back, and what else stays; every run leaves the same report
//! in `%TEMP%` as the quiet uninstall.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

// -- Crate Imports --
use super::install_links::{link_folder, link_names_install};
use super::person_look::person_look;
use super::reporting_hands::{ReportingHands, UninstallWork, work_of};
use super::run::{leave_report, report_lines};
use super::steps::{SettingsLeft, UninstallChoice, UninstallHands, UninstallReport, UninstallStop, run_steps};
use super::system_hands::SystemHands;
use crate::app::busy_marks::BusyMarks;
use crate::app::installer_window::{InstallerDriver, Reply, open_outside, run_installer_window};
use crate::app::takeover::Settled;
use crate::platform::{
    ComApartment, SIGN_IN_RUN, WorkerPoster, read_run_value, running_hexways, starts_this_hexway,
    windows_taskbar_hidden,
};
use crate::ui::{
    InstallerAction, InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram, LeftBehind,
    ProgressStep,
    RunFailure, RunProgress, SettingsEnd, TaskbarEnd,
};

/// Windows' own page for the taskbar's settings.
const TASKBAR_SETTINGS: &str = "ms-settings:taskbar";

/// Run the uninstaller's window for the installed copy `own_program` in
/// `folder`, holding the setup lock. Returns the program's exit code.
pub(super) fn uninstall_with_window(own_program: PathBuf, folder: PathBuf) -> ExitCode {
    let _apartment = ComApartment::enter_single_threaded();
    let facts = uninstall_facts(&folder, &own_program);
    let model = InstallerModel {
        program: InstallerProgram::Uninstaller,
        flow: InstallerFlow::Uninstall,
        page: InstallerPage::First,
        facts,
    };
    let driver = run_installer_window(model.clone(), person_look(), |poster| UninstallDriver {
        poster,
        own_program,
        folder,
        model,
        work: Arc::new(Mutex::new(UninstallWork::default())),
        worker: None,
        choice: UninstallChoice::KeepSettings,
        steps: Vec::new(),
        left: Vec::new(),
        finished: false,
    });
    match driver {
        Ok(driver) if driver.finished => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("hexway: the uninstaller's window could not open: {error}");
            ExitCode::FAILURE
        }
    }
}

/// What the first page says: what runs, holds the taskbar or is busy,
/// whether one of Hexway's shortcuts still names the install in `folder`,
/// and whether Start with Windows names this copy.
fn uninstall_facts(folder: &Path, own_program: &Path) -> InstallerFacts {
    let mut hands = SystemHands::new(folder.to_path_buf(), own_program.to_path_buf());
    // Hexway's and each module's program: a module's entry is one of the install's.
    let (names, programs) = (hands.read_names(), hands.programs());
    let shortcuts_there = names.shortcuts.iter().any(|(place, name)| {
        link_folder(*place).is_some_and(|links| link_names_install(&links.join(name), &programs))
    });
    let running = running_hexways();
    let marks = running.iter().fold(BusyMarks::default(), |marks, hexway| {
        marks.joined(BusyMarks::from_bits(hexway.busy_marks()))
    });
    let sign_in_this = read_run_value(SIGN_IN_RUN).ok().flatten().is_some_and(|command| starts_this_hexway(&command));
    InstallerFacts {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        installed: Some(env!("CARGO_PKG_VERSION").to_owned()),
        // A module's program open alone is no Hexway: it ends without a word.
        running: running.iter().any(|program| program.is_hexway()),
        holding: marks.holds_taskbar || windows_taskbar_hidden(),
        sign_in_this,
        shortcuts_there,
        busy: marks.busy(),
        bluetooth_guard: marks.bluetooth,
        ..InstallerFacts::default()
    }
}

/// The uninstaller's side of the window.
struct UninstallDriver {
    poster: WorkerPoster,
    own_program: PathBuf,
    folder: PathBuf,
    model: InstallerModel,
    work: Arc<Mutex<UninstallWork>>,
    worker: Option<JoinHandle<()>>,
    choice: UninstallChoice,
    steps: Vec<ProgressStep>,
    /// The folders that stay, which Open folder opens: those the Recycle
    /// Bin refused, then the install folder.
    left: Vec<PathBuf>,
    /// The uninstall ran to its end.
    finished: bool,
}

impl UninstallDriver {
    /// Run the steps on a worker; `ending` ends the running Hexways rather
    /// than ask them to quit.
    fn start(&mut self, ending: bool) -> Reply {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        *work_of(&self.work) = UninstallWork::default();
        let mut hands = SystemHands::new(self.folder.clone(), self.own_program.clone());
        if ending {
            hands = hands.ending();
        }
        let mut hands = ReportingHands { hands, work: Arc::clone(&self.work), poster: self.poster };
        let choice = self.choice;
        let spawned = std::thread::Builder::new().name("uninstall-work".to_owned()).spawn(move || {
            // The Recycle Bin's file operation runs in an apartment.
            let _apartment = ComApartment::enter_single_threaded();
            let report = run_steps(&mut hands, choice);
            work_of(&hands.work).report = Some(report);
            let _ = hands.poster.post(crate::platform::WorkerMessage { code: 0, payload: 0 });
        });
        match spawned {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => eprintln!("hexway: the uninstall could not start: {error}"),
        }
        self.show(self.progress(0, None))
    }

    /// The progress page at `index`, stopped on `failure`.
    fn progress(&self, index: usize, failure: Option<RunFailure>) -> InstallerPage {
        InstallerPage::Progress(RunProgress {
            steps: self.steps.clone(),
            index,
            fraction: 0.5,
            lock_from: 0,
            failure,
        })
    }

    fn show(&mut self, page: InstallerPage) -> Reply {
        self.model.page = page;
        Reply::Show(Box::new(self.model.clone()))
    }

    /// The page the finished `report` leads to.
    fn ended(&mut self, report: UninstallReport) -> InstallerPage {
        match report.stopped {
            None => {
                self.finished = true;
                let taskbar = taskbar_end(&report, &self.model.facts, windows_taskbar_hidden());
                let settings = match &report.settings {
                    SettingsLeft::Kept => SettingsEnd::Kept,
                    SettingsLeft::Recycled => SettingsEnd::Recycled,
                    SettingsLeft::NotRecycled(folders) => {
                        self.left = folders.clone();
                        SettingsEnd::NotRecycled(folders.iter().map(|folder| folder.display().to_string()).collect())
                    }
                };
                // Links never followed and names never acted on stay in the
                // folder, which stays with them.
                let unremoved = !report.links_left.is_empty() || !report.refused_names.is_empty();
                let folder = report.folder_left.clone().or_else(|| unremoved.then(|| self.folder.clone()));
                self.left.extend(folder.clone());
                let left = LeftBehind {
                    folder: folder.map(|folder| folder.display().to_string()),
                    other_sign_in: report.other_sign_in.is_some(),
                };
                InstallerPage::Done { settings, taskbar, left }
            }
            Some(UninstallStop::HexwayRunning | UninstallStop::HexwayUnwatched | UninstallStop::HolderRuns) => {
                self.progress(0, Some(RunFailure::NotQuitting))
            }
            Some(stop) => {
                eprintln!("hexway: the uninstall stopped: {stop:?}");
                let index = self.steps.iter().position(|step| *step == ProgressStep::Remove).unwrap_or(0);
                self.progress(index, Some(RunFailure::Other))
            }
        }
    }
}

impl InstallerDriver for UninstallDriver {
    fn act(&mut self, action: InstallerAction) -> Reply {
        match action {
            InstallerAction::Uninstall { remove_settings } => {
                self.choice = if remove_settings { UninstallChoice::RemoveSettings } else { UninstallChoice::KeepSettings };
                let facts = &self.model.facts;
                self.steps = [
                    (facts.running, ProgressStep::Close),
                    (facts.holding, ProgressStep::TaskbarBack),
                    (true, ProgressStep::Remove),
                    (remove_settings, ProgressStep::Recycle),
                ]
                .into_iter()
                .filter_map(|(shown, step)| shown.then_some(step))
                .collect();
                self.start(false)
            }
            InstallerAction::TryAgain => self.start(false),
            InstallerAction::EndHexway => self.start(true),
            InstallerAction::OpenFolder => {
                for folder in &self.left {
                    open_outside(folder.display().to_string(), |line| eprintln!("{line}"));
                }
                Reply::Nothing
            }
            InstallerAction::OpenTaskbarSettings => {
                open_outside(TASKBAR_SETTINGS.to_owned(), |line| eprintln!("{line}"));
                Reply::Nothing
            }
            InstallerAction::Stop | InstallerAction::Leave | InstallerAction::Finish { .. } => Reply::Close,
            _ => Reply::Nothing,
        }
    }

    fn on_report(&mut self) -> Reply {
        let (step, report) = {
            let mut work = work_of(&self.work);
            (work.step, work.report.take())
        };
        if let Some(report) = report {
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
            // The window shows what it can; the report in `%TEMP%` keeps
            // every fact, as the quiet uninstall's does.
            leave_report(&report_lines(&report));
            let page = self.ended(report);
            return self.show(page);
        }
        let InstallerPage::Progress(progress) = &self.model.page else {
            return Reply::Nothing;
        };
        let shown = progress.index;
        let reached = step.and_then(|step| self.steps.iter().position(|step_shown| *step_shown == step));
        match reached {
            Some(index) if index > shown => self.show(self.progress(index, None)),
            _ => Reply::Nothing,
        }
    }

    fn hold(&mut self, _held: bool) {}
}

impl Drop for UninstallDriver {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// What the end says of the Windows taskbar: back only when it had been
/// hidden and reads as shown now (`hidden_now`); a record that settled
/// nothing, a holder still running or a record of another Hexway's never
/// says it is back.
fn taskbar_end(report: &UninstallReport, facts: &InstallerFacts, hidden_now: bool) -> TaskbarEnd {
    if hidden_now {
        return TaskbarEnd::Unchanged;
    }
    match report.taskbar {
        Some(Settled::Restored { checked: false } | Settled::ShownOnly) => TaskbarEnd::AutoHideNotBack,
        Some(Settled::Restored { checked: true }) => TaskbarEnd::Back,
        None if facts.holding => TaskbarEnd::Back,
        Some(Settled::Nothing | Settled::HolderRuns | Settled::Foreign) | None => TaskbarEnd::Unchanged,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::taskbar_end;
    use crate::app::takeover::Settled;
    use crate::app::uninstall::steps::UninstallReport;
    use crate::ui::{InstallerFacts, TaskbarEnd};

    #[test]
    fn the_taskbar_is_back_only_when_it_was_hidden_and_reads_as_shown_now() {
        let holding = InstallerFacts { holding: true, ..InstallerFacts::default() };
        let idle = InstallerFacts::default();
        let settled = |taskbar| UninstallReport { taskbar, ..UninstallReport::default() };
        let restored = settled(Some(Settled::Restored { checked: true }));
        assert_eq!(taskbar_end(&restored, &holding, false), TaskbarEnd::Back);
        assert_eq!(taskbar_end(&restored, &holding, true), TaskbarEnd::Unchanged, "still hidden: never said back");
        for partly in [Settled::Restored { checked: false }, Settled::ShownOnly] {
            assert_eq!(taskbar_end(&settled(Some(partly)), &holding, false), TaskbarEnd::AutoHideNotBack);
        }
        for nothing in [Settled::Nothing, Settled::HolderRuns, Settled::Foreign] {
            assert_eq!(taskbar_end(&settled(Some(nothing)), &holding, false), TaskbarEnd::Unchanged, "{nothing:?}");
        }
        assert_eq!(taskbar_end(&settled(None), &holding, false), TaskbarEnd::Back, "the Hexway that quit gave it back");
        assert_eq!(taskbar_end(&settled(None), &idle, false), TaskbarEnd::Unchanged, "never hidden: not named");
    }
}
