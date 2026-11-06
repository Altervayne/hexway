//! Every shortcut of one run: Hexway's Start menu entry and desktop
//! shortcut, and the Start menu entries of each module the run places or
//! takes away. The end page speaks of Hexway's two alone; a module's entry
//! that cannot be written is said in Setup's report, as each one is.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::link_hands::{LinkHands, LinkTarget};
use super::link_plan::{LinkPlan, LinkWish};
use super::module_run::{ModuleWish, RunPrograms, module_link_wish};
use super::run_record::RecordLinks;
use super::setup_report::SetupReport;
use super::steps::LinksWritten;
use crate::config::{HEXWAY_PROGRAM, InstallRecord};

/// The shortcuts of one run.
pub(super) struct RunLinks {
    hexway: LinkHands,
    /// Each module's entries, by its token.
    modules: Vec<(&'static str, Vec<LinkHands>)>,
}

impl RunLinks {
    /// The links of `programs` in `folder` as `plan` says for Hexway's, in
    /// `places`, the Start menu's then the desktop's, over what `record`
    /// lists; what fails goes in `report`.
    pub(super) fn new(
        programs: &RunPrograms,
        folder: &Path,
        plan: LinkPlan,
        places: [Option<PathBuf>; 2],
        record: Option<&InstallRecord>,
        report: &SetupReport,
    ) -> RunLinks {
        let recorded = |token: &str| record.and_then(|record| record.programs.iter().find(|program| program.token == token));
        let hexway_record = recorded("hexway");
        let before = [
            hexway_record.and_then(|program| program.shortcuts.first().cloned()),
            hexway_record.and_then(|program| program.desktop.clone()),
        ];
        let target = LinkTarget::hexway(folder.join(HEXWAY_PROGRAM), folder.to_path_buf());
        let hexway = LinkHands::new(target, plan, places.clone(), before.clone(), report.clone());
        let modules = programs
            .modules
            .iter()
            .filter(|run| run.wish != ModuleWish::Leave)
            .map(|run| {
                let wish = module_link_wish(plan.start_menu, run, before[0].is_some());
                let module_plan = LinkPlan { start_menu: wish, desktop: LinkWish::Keep };
                let listed = recorded(run.module.token).map(|program| program.shortcuts.clone()).unwrap_or_default();
                let entries = run.module.entries.iter().map(|entry| {
                    let name = listed.iter().find(|name| name.eq_ignore_ascii_case(entry.shortcut)).cloned();
                    let target = LinkTarget::module_entry(run.module, entry, folder.to_path_buf());
                    LinkHands::new(target, module_plan, [places[0].clone(), None], [name, None], report.clone())
                });
                (run.module.token, entries.collect())
            })
            .collect();
        RunLinks { hexway, modules }
    }

    /// The names for the record: as they were until the run's links are
    /// written, then as they are.
    pub(super) fn recorded(&self) -> RecordLinks {
        let modules = self.modules.iter().map(|(token, entries)| {
            let names = entries.iter().filter_map(|links| links.recorded()[0].clone()).collect();
            (*token, names)
        });
        RecordLinks { hexway: self.hexway.recorded(), modules: modules.collect() }
    }

    /// Write, keep or take away every link; what Hexway's came to.
    pub(super) fn write(&mut self) -> LinksWritten {
        for (_, entries) in &mut self.modules {
            entries.iter_mut().for_each(|links| {
                links.write();
            });
        }
        self.hexway.write()
    }

    /// Take away the links the run made where there were none.
    pub(super) fn unwrite(&mut self) {
        self.hexway.unwrite();
        self.modules.iter_mut().flat_map(|(_, entries)| entries.iter_mut()).for_each(LinkHands::unwrite);
    }
}
