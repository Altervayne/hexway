//! Setup's hands on Hexway's two shortcuts, the Start menu entry and the
//! desktop shortcut, as the run's plan says. A link is written over, or
//! taken away, only when it is missing or names this install's program; a
//! link of the person's own that holds the name is left as it is and not
//! recorded, and is not reported. A link that cannot be written counts as
//! missing, said as blocked when Windows denied it, and what Windows said
//! goes in Setup's report. What the run made where there was nothing is
//! remembered, so an undo takes away only that.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::link_plan::{LinkPlan, LinkWish};
use super::setup_report::SetupReport;
use super::steps::LinksWritten;
use crate::app::install_folder::{resolved_folder, same_path_text};
use crate::config::{HEXWAY_SHORTCUT, ProgramRecord};
use crate::platform::{shortcut_target, write_shortcut};
use crate::ui::{LinkMissing, LinksMissing};

/// The shortcuts of one run.
pub(super) struct LinkHands {
    program: PathBuf,
    folder: PathBuf,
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
    /// The links to `program`, which starts in `folder`, as `plan` says, in
    /// `places`, over what `recorded` lists; what fails goes in `report`.
    pub(super) fn new(
        program: PathBuf,
        folder: PathBuf,
        plan: LinkPlan,
        places: [Option<PathBuf>; 2],
        recorded: Option<&ProgramRecord>,
        report: SetupReport,
    ) -> Self {
        let before = [recorded.and_then(|program| program.shortcut.clone()), recorded.and_then(|program| program.desktop.clone())];
        LinkHands { program, folder, plan, places, after: before.clone(), before, made: Vec::new(), report }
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

    /// Whether the link at `link` names this install's program, as written
    /// or, through a link on the way, as the file system resolves it.
    fn ours(&self, link: &Path) -> bool {
        shortcut_target(link).is_some_and(|target| {
            same_path_text(&target, &self.program)
                || resolved_folder(&target).is_some_and(|target| same_path_text(&target, &self.program))
        })
    }

    /// One link in `place`, the record's `slot`: its name as the record
    /// lists it afterwards, and why it is missing when it was meant.
    fn one(&mut self, place: Option<PathBuf>, wish: LinkWish, slot: usize) -> (Option<String>, Option<LinkMissing>) {
        let recorded = self.before[slot].clone();
        let Some(place) = place else {
            self.report.note("hexway: Windows names no folder for one of Hexway's shortcuts".to_owned());
            return (None, (wish == LinkWish::Write).then_some(LinkMissing::Failed));
        };
        match wish {
            LinkWish::Write => {
                let name = recorded.unwrap_or_else(|| HEXWAY_SHORTCUT.to_owned());
                let link = place.join(&name);
                let there = link.exists();
                // The person's own link under that name stays theirs; a
                // shortcut by that name is there, so nothing is missing.
                if there && !self.ours(&link) {
                    return (None, None);
                }
                match write_shortcut(&link, &self.program, &self.folder, "Hexway") {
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
                if let Err(failed) = write_shortcut(&link, &self.program, &self.folder, "Hexway") {
                    self.report.note(format!("hexway: {} was not written again: {}", link.display(), failed.reason));
                }
                (Some(name), None)
            }
            LinkWish::Remove => {
                for name in recorded.iter().map(String::as_str).chain([HEXWAY_SHORTCUT]) {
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
    use super::LinkHands;
    use crate::app::installer::link_plan::{LinkPlan, LinkWish};
    use crate::app::installer::setup_report::{REPORT_FILE_NAME, SetupReport};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::ProgramRecord;
    use crate::platform::{ComApartment, shortcut_target, write_shortcut};
    use crate::ui::LinkMissing;

    fn hands(scratch: &ScratchFolder, recorded: Option<&ProgramRecord>) -> LinkHands {
        let folder = scratch.path.join("Hexway");
        let plan = LinkPlan { start_menu: LinkWish::Keep, desktop: LinkWish::Keep };
        let report = SetupReport::new(&scratch.path, "hexway: Setup".to_owned());
        LinkHands::new(folder.join("hexway.exe"), folder, plan, [None, None], recorded, report)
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
        let recorded = ProgramRecord { shortcut: Some("Hexway.lnk".to_owned()), ..ProgramRecord::default() };
        let mut links = hands(&scratch, Some(&recorded));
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
