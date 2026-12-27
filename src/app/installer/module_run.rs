//! What one run does with each module, from its box on the modules page and
//! whether it is installed: a ticked module is placed, the new version over
//! the old; an installed one unticked goes, with its Start menu entries, its
//! settings kept; one neither ticked nor installed is left alone. A module
//! that is part of Hexway's own program places and removes no file: only the
//! record tells it apart. The licence files go beside the programs in every
//! run. A module's Start menu entries follow Hexway's entry: written or taken
//! away as the Start menu box says on a fresh install and a repair; on an
//! update, kept when still there and never put back once the person deleted
//! one, and given to a module the update adds only when Hexway's own entry is
//! recorded.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::link_plan::LinkWish;
use super::payload::{PayloadProgram, licence_files};
use crate::config::{InstallRecord, Module, ModuleProgram};
use crate::ui::InstallerFlow;

/// What a run does with one module's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModuleWish {
    Place,
    /// Installed and unticked: its program and its entries go, its own data
    /// stays.
    Remove,
    Leave,
}

/// One module of a run: the program Setup carries for it, none for a module
/// that is part of Hexway's own, whether it was installed before, and what
/// the run does with it.
#[derive(Clone, Copy)]
pub(super) struct ModuleRun {
    pub(super) module: &'static ModuleProgram,
    pub(super) program: Option<&'static PayloadProgram>,
    pub(super) installed: bool,
    pub(super) wish: ModuleWish,
}

impl ModuleRun {
    /// Whether the run adds a module with no file to place, which the record
    /// lists only once the install stands.
    pub(super) fn awaits(&self) -> bool {
        self.wish == ModuleWish::Place && !self.installed && self.module.file.is_none()
    }
}

/// The programs of one run: Hexway's, and each module Setup carries.
#[derive(Clone)]
pub(super) struct RunPrograms {
    pub(super) hexway: &'static PayloadProgram,
    pub(super) modules: Vec<ModuleRun>,
    /// The person asked for the clipboard history to go; off unless they did,
    /// and nothing when Hexboard is in the install after the run.
    pub(super) delete_history: bool,
}

impl RunPrograms {
    /// Hexway alone, with no module carried.
    #[cfg(test)]
    pub(super) fn hexway_alone(hexway: &'static PayloadProgram) -> RunPrograms {
        RunPrograms { hexway, modules: Vec::new(), delete_history: false }
    }

    /// The programs the run places, Hexway's first.
    pub(super) fn placed(&self) -> impl Iterator<Item = &'static PayloadProgram> + '_ {
        let modules = self.modules.iter().filter(|run| run.wish == ModuleWish::Place).filter_map(|run| run.program);
        std::iter::once(self.hexway).chain(modules)
    }

    /// The files the run places: its programs, then the licence files.
    pub(super) fn files(&self) -> impl Iterator<Item = &'static PayloadProgram> + '_ {
        self.placed().chain(licence_files())
    }

    /// The modules the run takes away.
    pub(super) fn removed(&self) -> impl Iterator<Item = &'static ModuleProgram> + '_ {
        self.modules.iter().filter(|run| run.wish == ModuleWish::Remove).map(|run| run.module)
    }

    /// The modules listed only once the install stands.
    pub(super) fn awaiting(&self) -> impl Iterator<Item = &ModuleRun> + '_ {
        self.modules.iter().filter(|run| run.awaits())
    }

    /// Whether the clipboard history goes: only when asked, and only while
    /// Hexboard is taken away or not installed.
    pub(super) fn deletes_history(&self) -> bool {
        let stays = |run: &ModuleRun| run.module.module == Module::Hexboard && run.wish == ModuleWish::Place;
        self.delete_history && !self.modules.iter().any(stays)
    }

    /// What the files the run places take, in bytes: the room staging
    /// needs, and what the install takes once they are in place.
    pub(super) fn size(&self) -> u64 {
        self.files().map(|file| file.bytes.len() as u64).sum()
    }

    /// The files the swap places and the files it takes away.
    pub(super) fn swap_names(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        (self.files().map(|file| file.name).collect(), self.removed().filter_map(|module| module.file).collect())
    }

    /// What Setup's report says of the run of `flow` into `folder`: the
    /// version, then what it does with each module.
    pub(super) fn report_lines(&self, flow: InstallerFlow, folder: &Path) -> Vec<String> {
        let run = format!("hexway: the run: {} {flow:?}, in {}", self.hexway.version, folder.display());
        let modules = self.modules.iter().map(|run| format!("hexway: {}: {:?}", run.module.name, run.wish));
        std::iter::once(run).chain(modules).collect()
    }
}

/// Whether `record` says `module` is installed. Hexboard, which records, is not
/// when an install stopped halfway: that one may have been removing it, so the
/// person is asked again and nothing of the old record brings it back.
pub(super) fn is_installed(record: Option<&InstallRecord>, module: &ModuleProgram) -> bool {
    record.is_some_and(|record| record.lists(module)) && !left_halfway(record, module)
}

/// Whether `module` is Hexboard, listed in the record of an install that
/// stopped halfway.
pub(super) fn left_halfway(record: Option<&InstallRecord>, module: &ModuleProgram) -> bool {
    module.module == Module::Hexboard && record.is_some_and(|record| record.interrupted() && record.lists(module))
}

/// What a run does with a module `installed` or not, its box `ticked`.
pub(super) fn module_wish(installed: bool, ticked: bool) -> ModuleWish {
    match (installed, ticked) {
        (_, true) => ModuleWish::Place,
        (true, false) => ModuleWish::Remove,
        (false, false) => ModuleWish::Leave,
    }
}

/// What a run does to each Start menu entry of a module it handles as
/// `run` says, when it does `hexway` to Hexway's own entry;
/// `hexway_entry` is whether that one is recorded.
pub(super) fn module_link_wish(hexway: LinkWish, run: &ModuleRun, hexway_entry: bool) -> LinkWish {
    match (run.wish, hexway) {
        (ModuleWish::Remove, _) => LinkWish::Remove,
        (ModuleWish::Leave, _) => LinkWish::Keep,
        (ModuleWish::Place, LinkWish::Keep) if !run.installed && hexway_entry => LinkWish::Write,
        (ModuleWish::Place, wish) => wish,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ModuleRun, ModuleWish, RunPrograms, module_link_wish, module_wish};
    use crate::app::installer::link_plan::{LinkWish, link_plan};
    use crate::app::installer::payload::{PayloadProgram, licence_files};
    use crate::config::{HEXBOARD_PROGRAM, LICENCE_FILES, MODULE_PROGRAMS};
    use crate::ui::InstallerFlow;

    const HEXWAY: PayloadProgram = PayloadProgram { name: "hexway.exe", bytes: b"w", sha256: "", version: "1.1.0" };
    const HEXPICK: PayloadProgram = PayloadProgram { name: "hexpick.exe", bytes: b"p", sha256: "", version: "1.1.0" };

    fn run(installed: bool, wish: ModuleWish) -> ModuleRun {
        ModuleRun { module: &MODULE_PROGRAMS[0], program: Some(&HEXPICK), installed, wish }
    }

    #[test]
    fn a_fresh_install_leaves_an_unticked_module_and_unticking_an_installed_one_removes_it() {
        assert_eq!(module_wish(false, false), ModuleWish::Leave, "fresh: unticked, nothing happens");
        assert_eq!(module_wish(false, true), ModuleWish::Place);
        assert_eq!(module_wish(true, true), ModuleWish::Place, "an update places the new version");
        assert_eq!(module_wish(true, false), ModuleWish::Remove);
    }

    #[test]
    fn the_run_places_hexway_first_then_each_ticked_module_and_names_the_ones_that_go() {
        let placed = RunPrograms { hexway: &HEXWAY, modules: vec![run(false, ModuleWish::Place)], delete_history: false };
        let names: Vec<&str> = placed.placed().map(|program| program.name).collect();
        assert_eq!(names, ["hexway.exe", "hexpick.exe"]);
        assert_eq!(placed.removed().count(), 0);
        let removed = RunPrograms { hexway: &HEXWAY, modules: vec![run(true, ModuleWish::Remove)], delete_history: false };
        assert_eq!(removed.placed().count(), 1);
        assert_eq!(removed.removed().map(|module| module.token).collect::<Vec<_>>(), ["hexpick"]);
        assert_eq!(RunPrograms::hexway_alone(&HEXWAY).placed().count(), 1);
    }

    #[test]
    fn a_module_with_no_program_places_nothing_and_takes_no_file_away() {
        let board = |installed, wish| ModuleRun { module: &HEXBOARD_PROGRAM, program: None, installed, wish };
        let licences: usize = licence_files().iter().map(|file| file.bytes.len()).sum();
        for (installed, wish) in [(false, ModuleWish::Place), (true, ModuleWish::Place), (true, ModuleWish::Remove), (false, ModuleWish::Leave)] {
            let modules = vec![run(false, ModuleWish::Place), board(installed, wish)];
            let programs = RunPrograms { hexway: &HEXWAY, modules, delete_history: true };
            let files = ["hexway.exe", "hexpick.exe"].into_iter().chain(LICENCE_FILES).collect();
            assert_eq!(programs.swap_names(), (files, Vec::new()), "{wish:?}");
            assert_eq!(programs.size(), 2 + licences as u64, "Hexway and Hexpick, a byte each, and the licence files");
            assert_eq!(programs.awaiting().count(), usize::from(!installed && wish == ModuleWish::Place));
            assert_eq!(programs.deletes_history(), wish != ModuleWish::Place, "{wish:?}: never while it stays");
            let unasked = RunPrograms { delete_history: false, ..programs };
            assert!(!unasked.deletes_history(), "off unless asked");
        }
    }

    #[test]
    fn a_module_s_entries_follow_hexway_s_and_an_update_never_puts_back_a_deleted_one() {
        let new = run(false, ModuleWish::Place);
        for flow in [InstallerFlow::Install, InstallerFlow::Repair] {
            for ticked in [true, false] {
                let hexway = link_plan(flow, ticked, false).start_menu;
                assert_eq!(module_link_wish(hexway, &new, false), hexway, "{flow:?}: the Start menu box");
            }
        }
        let kept = run(true, ModuleWish::Place);
        for flow in [InstallerFlow::Update, InstallerFlow::Older] {
            let hexway = link_plan(flow, true, true).start_menu;
            assert_eq!(module_link_wish(hexway, &kept, true), LinkWish::Keep, "{flow:?}: what is there stays");
            assert_eq!(module_link_wish(hexway, &new, true), LinkWish::Write, "{flow:?}: added beside Hexway's");
            assert_eq!(module_link_wish(hexway, &new, false), LinkWish::Keep, "{flow:?}: Hexway has none");
        }
        assert_eq!(module_link_wish(LinkWish::Write, &run(true, ModuleWish::Remove), true), LinkWish::Remove);
        assert_eq!(module_link_wish(LinkWish::Write, &run(false, ModuleWish::Leave), true), LinkWish::Keep);
    }
}
