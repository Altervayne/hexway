//! What Setup's hands begin a run with, and the two files of the install they
//! name: its program and its record.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::facts::SetupFacts;
use super::link_plan::LinkPlan;
use super::module_run::RunPrograms;
use super::outside_places::OutsidePlaces;
use super::record_before::BeforeRun;
use super::run_links::RunLinks;
use super::run_record::{Answers, run_record};
use super::setup_report::SetupReport;
use super::staging::Staging;
use super::system_hands::SystemHands;
use super::work::WorkLink;
use crate::app::start_with_windows::SystemSignIn;
use crate::config::{HEXWAY_PROGRAM, INSTALL_RECORD_FILE_NAME, InstallRecord};

impl SystemHands {
    /// The hands of one run of `programs`, which adds to `report`.
    pub(super) fn new(
        programs: RunPrograms,
        facts: SetupFacts,
        link: WorkLink,
        answers: Answers,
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
            answers,
            report,
            sign_in: Box::new(SystemSignIn),
            outside,
            staging,
            links,
            made_folder: false,
            asked_to_quit: false,
            before: BeforeRun::default(),
            apps_entry_before: None,
            opened: None,
            gone_back: None,
        }
    }

    pub(super) fn program(&self) -> PathBuf {
        self.facts.folder.join(HEXWAY_PROGRAM)
    }

    pub(super) fn record_path(&self) -> PathBuf {
        self.facts.folder.join(INSTALL_RECORD_FILE_NAME)
    }

    /// The record this run writes: under way, the old and new files listed
    /// together, or done, exact.
    pub(super) fn record(&self, under_way: bool) -> InstallRecord {
        run_record(&self.facts, &self.programs, &self.answers, &self.links.recorded(), under_way)
    }
}
