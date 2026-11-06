//! Starting a Setup run from its first page: the running Hexways read again,
//! the job built from the flow and the page's boxes, and the run handed to
//! the `setup-work` thread with Setup's own hands, which add to the report
//! the window already keeps.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;

// -- Crate Imports --
use super::driver::{SetupDriver, progress};
use super::facts::read_running;
use super::link_plan::{commit_step, link_plan};
use super::module_run::{ModuleRun, RunPrograms, is_installed, module_wish};
use super::outside_places::OutsidePlaces;
use super::payload::{PayloadProgram, carried_modules};
use super::sign_in::sign_in_for;
use super::steps::{InstallJob, run_install};
use super::system_hands::SystemHands;
use super::work::{SetupWork, WorkLink, work_of};
use crate::app::installer_window::Reply;
use crate::config::InstallRecord;
use crate::platform::ComApartment;
use crate::ui::InstallerFlow;

/// The first page's boxes, and the screen tools page's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Boxes {
    pub(super) start_with_windows: bool,
    pub(super) start_menu: bool,
    pub(super) desktop: bool,
    /// Each carried module's box, bit by bit in the facts' order.
    pub(super) modules: u32,
}

/// The programs a run of `hexway` places, each carried module as its box,
/// `ticked`, and its install say.
fn run_programs(hexway: &'static PayloadProgram, record: Option<&InstallRecord>, ticked: u32) -> RunPrograms {
    let modules = carried_modules().into_iter().enumerate().map(|(index, (module, program))| {
        let installed = is_installed(record, module);
        ModuleRun { module, program, installed, wish: module_wish(installed, ticked & (1 << index) != 0) }
    });
    RunPrograms { hexway, modules: modules.collect() }
}

impl SetupDriver {
    /// Start the run of the first page's flow.
    pub(super) fn begin(&mut self, boxes: Boxes) -> Reply {
        let Some(payload) = self.payload else {
            return Reply::Nothing;
        };
        // The page never offers it; an elevated Setup installs nothing.
        if self.facts.shown.elevated {
            self.report.note("hexway: Setup refuses to begin: it runs as administrator".to_owned());
            return Reply::Nothing;
        }
        read_running(&mut self.facts);
        self.facts.shown.refused = None;
        self.model.facts = self.facts.shown.clone();
        let flow = self.facts.flow;
        let fresh = flow == InstallerFlow::Install;
        let sign_in =
            sign_in_for(fresh, self.facts.run_value.is_some(), self.facts.shown.run_other, boxes.start_with_windows);
        let links = link_plan(flow, boxes.start_menu, boxes.desktop);
        let recorded = self.facts.shown.start_menu_recorded || self.facts.shown.desktop_recorded;
        let job = InstallJob {
            flow,
            running: self.facts.shown.running,
            version_change: self.facts.version_change,
            sign_in,
            links,
            commit: commit_step(flow, links, recorded),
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
        let outside = OutsidePlaces::this_pc();
        let report = self.report.clone();
        let programs = run_programs(payload, self.facts.record.as_ref(), boxes.modules);
        let mut hands = SystemHands::new(programs, self.facts.clone(), link, self.language.clone(), links, outside, report);
        let worker_job = job.clone();
        let spawned = std::thread::Builder::new().name("setup-work".to_owned()).spawn(move || {
            // The shortcuts' link object runs in an apartment.
            let _apartment = ComApartment::enter_multithreaded();
            let end = run_install(&mut hands, &worker_job);
            hands.report.note(format!("hexway: the run ended: {end:?}"));
            hands.link.say(|work| work.end = Some(end));
        });
        let steps = job.steps();
        self.job = Some(job);
        match spawned {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                self.report.note(format!("hexway: the install could not start: {error}"));
                return Reply::Nothing;
            }
        }
        self.show(progress(steps, 0, 0.0, None))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Boxes;
    use crate::app::installer::driver::SetupDriver;
    use crate::app::installer::facts::{SetupPlaces, damaged};
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::payload::PayloadProgram;
    use crate::app::installer::setup_report::{REPORT_FILE_NAME, SetupReport};
    use crate::app::installer_window::Reply;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::platform::WorkerPoster;
    use crate::ui::{InstallerModel, InstallerPage, InstallerProgram};

    #[test]
    fn an_elevated_setup_never_begins_a_run() {
        let scratch = ScratchFolder::new("run_start_elevated");
        let setting = SetupPlaces { default_folder: scratch.path.join("Hexway"), places: FolderPlaces::default() };
        let mut facts = damaged(&setting);
        facts.shown.elevated = true;
        let shown = facts.shown.clone();
        let model = InstallerModel { program: InstallerProgram::Setup, flow: facts.flow, page: InstallerPage::First, facts: shown };
        let program = PayloadProgram { name: "hexway.exe", bytes: b"x", sha256: "", version: "1.0.0" };
        let payload: &'static PayloadProgram = Box::leak(Box::new(program));
        let report = SetupReport::new(&scratch.path, "hexway: Setup".to_owned());
        let mut driver = SetupDriver::new(Some(payload), facts, model, WorkerPoster::nowhere(), "en", report);
        let reply = driver.begin(Boxes { start_with_windows: false, start_menu: true, desktop: false, modules: 0 });
        assert!(matches!(reply, Reply::Nothing) && driver.worker.is_none() && driver.job.is_none());
        let said = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("the report");
        assert!(said.contains("hexway: Setup refuses to begin: it runs as administrator"), "{said}");
    }
}
