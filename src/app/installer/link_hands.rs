//! Setup's hands on one program's two shortcuts, its Start menu entry and
//! its desktop shortcut, as the run's plan says: Hexway's, and each entry
//! of a module's program, which has a Start menu entry only. A link is
//! written over, or taken away, only when it is missing or names this
//! install's program; a link of the person's own that holds the name is left
//! as it is and not recorded, and is not reported. A link that cannot be
//! written counts as missing, said as blocked when Windows denied it, and
//! what Windows said goes in Setup's report. What the run made where there
//! was nothing is remembered, so an undo takes away only that.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::link_plan::{LinkPlan, LinkWish};
use super::setup_report::SetupReport;
use super::steps::LinksWritten;
use crate::app::install_folder::{resolved_folder, same_path_text};
use crate::config::{HEXWAY_SHORTCUT, ModuleEntry, ModuleProgram};
use crate::platform::{ShortcutFailed, shortcut_target, write_program_shortcut};
use crate::ui::{LinkMissing, LinksMissing};

/// What a program's links open, and how they show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LinkTarget {
    pub(super) program: PathBuf,
    /// The folder the program starts in.
    pub(super) folder: PathBuf,
    /// The link's file name when none is recorded.
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) arguments: &'static str,
    /// The program's icon the link shows, by its position.
    pub(super) icon: i32,
}

impl LinkTarget {
    /// Hexway's links, to `hexway.exe` in `folder`.
    pub(super) fn hexway(program: PathBuf, folder: PathBuf) -> LinkTarget {
        LinkTarget { program, folder, name: HEXWAY_SHORTCUT, description: "Hexway", arguments: "", icon: 0 }
    }

    /// The link of `module`'s `entry`, to its program in `folder`; none when
    /// the module has no program of its own to open.
    pub(super) fn module_entry(module: &ModuleProgram, entry: &'static ModuleEntry, folder: PathBuf) -> Option<LinkTarget> {
        let program = folder.join(module.file?);
        let description = entry.shortcut.strip_suffix(".lnk").unwrap_or(entry.shortcut);
        let (name, arguments, icon) = (entry.shortcut, entry.arguments, entry.icon);
        Some(LinkTarget { program, folder, name, description, arguments, icon })
    }
}

/// Whether the link at `link` names `program`, as written or, through a
/// link on the way, as the file system resolves it.
pub(super) fn opens(link: &Path, program: &Path) -> bool {
    shortcut_target(link).is_some_and(|target| {
        same_path_text(&target, program) || resolved_folder(&target).is_some_and(|target| same_path_text(&target, program))
    })
}

/// The shortcuts of one program in one run.
pub(super) struct LinkHands {
    target: LinkTarget,
    plan: LinkPlan,
    /// The Start menu's Programs folder and the desktop.
    places: [Option<PathBuf>; 2],
    /// The names the record held before the run: the Start menu's, the
    /// desktop's.
    before: [Option<String>; 2],
    /// The names the record holds after the run.
    after: [Option<String>; 2],
    /// The links the run made where there were none.
    made: Vec<PathBuf>,
    report: SetupReport,
}

impl LinkHands {
    /// The links to `target` as `plan` says, in `places`, over the names
    /// the record lists, `before`; what fails goes in `report`.
    pub(super) fn new(
        target: LinkTarget,
        plan: LinkPlan,
        places: [Option<PathBuf>; 2],
        before: [Option<String>; 2],
        report: SetupReport,
    ) -> Self {
        LinkHands { target, plan, places, after: before.clone(), before, made: Vec::new(), report }
    }

    /// The Start menu's and the desktop's names for the record: as they were
    /// until the run's links are written, then as they are.
    pub(super) fn recorded(&self) -> [Option<String>; 2] {
        self.after.clone()
    }

    /// Write, keep or take away both links.
    pub(super) fn write(&mut self) -> LinksWritten {
        let [start_menu, desktop] = self.places.clone();
        let (start_name, start_missing) = self.one(start_menu, self.plan.start_menu, 0);
        let (desktop_name, desktop_missing) = self.one(desktop, self.plan.desktop, 1);
        let start_entry = start_name.is_some();
        self.after = [start_name, desktop_name];
        LinksWritten { missing: LinksMissing { start_menu: start_missing, desktop: desktop_missing }, start_entry }
    }

    /// Take away the links the run made where there were none, and list
    /// what the record held before.
    pub(super) fn unwrite(&mut self) {
        for link in self.made.drain(..) {
            let _ = std::fs::remove_file(link);
        }
        self.after = self.before.clone();
    }

    /// Whether the link at `link` names this install's program.
    fn ours(&self, link: &Path) -> bool {
        opens(link, &self.target.program)
    }

    /// Write the link at `link` to the target.
    fn write_link(&self, link: &Path) -> Result<(), ShortcutFailed> {
        let target = &self.target;
        let shown = (target.arguments, target.icon);
        write_program_shortcut(link, &target.program, &target.folder, target.description, shown)
    }

    /// One link in `place`, the record's `slot`: its name as the record
    /// lists it afterwards, and why it is missing when it was meant.
    fn one(&mut self, place: Option<PathBuf>, wish: LinkWish, slot: usize) -> (Option<String>, Option<LinkMissing>) {
        let recorded = self.before[slot].clone();
        // Nothing recorded to keep: nothing to look for.
        if wish == LinkWish::Keep && recorded.is_none() {
            return (None, None);
        }
        let Some(place) = place else {
            self.report.note("hexway: Windows names no folder for one of Hexway's shortcuts".to_owned());
            return (None, (wish == LinkWish::Write).then_some(LinkMissing::Failed));
        };
        match wish {
            LinkWish::Write => {
                let name = recorded.unwrap_or_else(|| self.target.name.to_owned());
                let link = place.join(&name);
                let there = link.exists();
                // The person's own link under that name stays theirs; a
                // shortcut by that name is there, so nothing is missing.
                if there && !self.ours(&link) {
                    return (None, None);
                }
                match self.write_link(&link) {
                    Ok(()) => {
                        if !there {
                            self.made.push(link);
                        }
                        (Some(name), None)
                    }
                    Err(failed) => {
                        self.report.note(format!("hexway: {} was not written: {}", link.display(), failed.reason));
                        (None, Some(if failed.refused { LinkMissing::Blocked } else { LinkMissing::Failed }))
                    }
                }
            }
            LinkWish::Keep => {
                let Some(name) = recorded else {
                    return (None, None);
                };
                let link = place.join(&name);
                if !self.ours(&link) {
                    return (None, None);
                }
                // Still Hexway's, it keeps working whether or not the
                // rewrite lands: the program's path is the same.
                if let Err(failed) = self.write_link(&link) {
                    self.report.note(format!("hexway: {} was not written again: {}", link.display(), failed.reason));
                }
                (Some(name), None)
            }
            LinkWish::Remove => {
                for name in recorded.iter().map(String::as_str).chain([self.target.name]) {
                    let link = place.join(name);
                    if self.ours(&link) {
                        let _ = std::fs::remove_file(link);
                    }
                }
                (None, None)
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LinkHands, LinkTarget};
    use crate::app::installer::link_plan::{LinkPlan, LinkWish};
    use crate::app::installer::setup_report::{REPORT_FILE_NAME, SetupReport};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::HEXSPAN_PROGRAM;
    use crate::platform::{ComApartment, shortcut_target, write_shortcut};
    use crate::ui::LinkMissing;

    fn hands(scratch: &ScratchFolder, recorded: Option<&str>) -> LinkHands {
        let folder = scratch.path.join("Hexway");
        let plan = LinkPlan { start_menu: LinkWish::Keep, desktop: LinkWish::Keep };
        let report = SetupReport::new(&scratch.path, "hexway: Setup".to_owned());
        let before = [recorded.map(str::to_owned), None];
        LinkHands::new(LinkTarget::hexway(folder.join("hexway.exe"), folder), plan, [None, None], before, report)
    }

    #[test]
    fn a_module_entry_is_written_under_its_own_name_and_an_update_never_puts_back_a_deleted_one() {
        let _apartment = ComApartment::enter_single_threaded();
        let scratch = ScratchFolder::new("links_module");
        let (folder, place) = (scratch.path.join("Hexway"), scratch.path.join("Programs"));
        std::fs::create_dir_all(&place).expect("scratch");
        let report = SetupReport::new(&scratch.path, "hexway: Setup".to_owned());
        let plan = LinkPlan { start_menu: LinkWish::Write, desktop: LinkWish::Keep };
        let hexspan = LinkTarget::module_entry(&HEXSPAN_PROGRAM, &HEXSPAN_PROGRAM.entries[0], folder.clone()).expect("Hexspan has a program");
        assert_eq!((hexspan.name, hexspan.description, hexspan.arguments, hexspan.icon), ("Hexspan.lnk", "Hexspan", "", 0));
        let places = [Some(place.clone()), None];
        let mut fresh = LinkHands::new(hexspan.clone(), plan, places.clone(), [None, None], report.clone());
        assert!(fresh.write().start_entry);
        assert_eq!(fresh.recorded(), [Some("Hexspan.lnk".to_owned()), None], "no desktop shortcut for a module");
        assert_eq!(shortcut_target(&place.join("Hexspan.lnk")), Some(folder.join("hexspan.exe")));
        std::fs::remove_file(place.join("Hexspan.lnk")).expect("the person deletes it");
        let keep = LinkPlan { start_menu: LinkWish::Keep, desktop: LinkWish::Keep };
        let recorded = [Some("Hexspan.lnk".to_owned()), None];
        let mut update = LinkHands::new(hexspan, keep, places, recorded, report);
        assert!(!update.write().start_entry);
        assert!(!place.join("Hexspan.lnk").exists(), "an update never recreates it");
        assert_eq!(update.recorded(), [None, None]);
    }

    #[test]
    fn a_link_is_written_over_or_taken_away_only_when_it_is_hexway_s() {
        let _apartment = ComApartment::enter_single_threaded();
        let scratch = ScratchFolder::new("links");
        let place = scratch.path.join("Desktop");
        std::fs::create_dir_all(&place).expect("scratch");
        let mut links = hands(&scratch, None);
        assert_eq!(links.one(Some(place.clone()), LinkWish::Write, 1), (Some("Hexway.lnk".to_owned()), None));
        assert_eq!(links.made, [place.join("Hexway.lnk")], "made where there was none");
        links.unwrite();
        assert!(!place.join("Hexway.lnk").exists(), "the undo takes it away");
        let mine = scratch.path.join("mine.exe");
        write_shortcut(&place.join("Hexway.lnk"), &mine, &scratch.path, "Mine").expect("the person's own");
        assert_eq!(links.one(Some(place.clone()), LinkWish::Write, 1), (None, None), "theirs: left, not reported");
        assert_eq!(links.one(Some(place.clone()), LinkWish::Remove, 1), (None, None));
        assert_eq!(shortcut_target(&place.join("Hexway.lnk")), Some(mine), "never taken away");
        assert_eq!(links.one(None, LinkWish::Write, 0), (None, Some(LinkMissing::Failed)), "no folder to write in");
        let gone = scratch.path.join("Gone");
        assert_eq!(links.one(Some(gone.clone()), LinkWish::Write, 0), (None, Some(LinkMissing::Failed)), "not Windows' refusal");
        let report = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("the report");
        let written = format!("hexway: {} was not written: ", gone.join("Hexway.lnk").display());
        assert!(report.contains(&written), "what Windows said goes in the report: {report}");
        assert!(report.contains("hexway: Windows names no folder for one of Hexway's shortcuts"), "{report}");
    }

    #[test]
    fn an_update_writes_again_only_a_recorded_link_still_there() {
        let _apartment = ComApartment::enter_single_threaded();
        let scratch = ScratchFolder::new("links_keep");
        let place = scratch.path.join("Programs");
        std::fs::create_dir_all(&place).expect("scratch");
        let mut links = hands(&scratch, Some("Hexway.lnk"));
        assert_eq!(links.one(Some(place.clone()), LinkWish::Keep, 0), (None, None), "deleted: never put back");
        assert!(!place.join("Hexway.lnk").exists());
        let mut fresh = hands(&scratch, None);
        fresh.one(Some(place.clone()), LinkWish::Write, 0);
        assert_eq!(links.one(Some(place.clone()), LinkWish::Keep, 0), (Some("Hexway.lnk".to_owned()), None));
        assert_eq!(links.one(Some(place.clone()), LinkWish::Keep, 1), (None, None), "none recorded: none added");
        assert_eq!(links.one(Some(place.clone()), LinkWish::Remove, 0), (None, None));
        assert!(!place.join("Hexway.lnk").exists(), "Hexway's own goes");
    }
}
