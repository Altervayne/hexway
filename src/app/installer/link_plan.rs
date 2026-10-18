//! What a run does to Hexway's two shortcuts, the Start menu entry and the
//! desktop shortcut. A fresh install and a repair follow the boxes: ticked,
//! the link is written, or put back when the person deleted it; unticked,
//! it goes when it is still Hexway's. An update or an older version respects
//! what the person did since: a recorded link still there is written again,
//! one they deleted stays deleted, and none is ever added.

// -- Crate Imports --
use crate::ui::{InstallerFlow, ProgressStep};

/// What a run does to one shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LinkWish {
    /// Write it, unless a link of someone else's holds its name.
    Write,
    /// Take it away when it is Hexway's.
    Remove,
    /// Write it again only when it is recorded, there and Hexway's.
    Keep,
}

/// What a run does to both shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LinkPlan {
    pub(super) start_menu: LinkWish,
    pub(super) desktop: LinkWish,
}

/// The plan for `flow`, with the page's two boxes.
pub(super) fn link_plan(flow: InstallerFlow, start_menu: bool, desktop: bool) -> LinkPlan {
    let follow = |ticked: bool| if ticked { LinkWish::Write } else { LinkWish::Remove };
    match flow {
        InstallerFlow::Install | InstallerFlow::Repair => LinkPlan { start_menu: follow(start_menu), desktop: follow(desktop) },
        InstallerFlow::Update | InstallerFlow::Older | InstallerFlow::Uninstall => {
            LinkPlan { start_menu: LinkWish::Keep, desktop: LinkWish::Keep }
        }
    }
}

/// The step the progress line names at the commit point: adding the
/// shortcuts on a fresh install, updating those a repair or an update
/// touches, or placing the files when there are none. `recorded` is whether
/// the record lists a shortcut.
pub(super) fn commit_step(flow: InstallerFlow, plan: LinkPlan, recorded: bool) -> ProgressStep {
    let writes = [plan.start_menu, plan.desktop].contains(&LinkWish::Write);
    match flow {
        InstallerFlow::Install if writes => ProgressStep::Shortcuts,
        InstallerFlow::Repair if writes || recorded => ProgressStep::ShortcutsUpdate,
        InstallerFlow::Update | InstallerFlow::Older if recorded => ProgressStep::ShortcutsUpdate,
        _ => ProgressStep::Placing,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LinkPlan, LinkWish, commit_step, link_plan};
    use crate::ui::{InstallerFlow, ProgressStep};

    #[test]
    fn a_fresh_install_and_a_repair_follow_the_boxes_and_an_update_keeps_what_is_there() {
        let plan = link_plan(InstallerFlow::Install, true, false);
        assert_eq!(plan, LinkPlan { start_menu: LinkWish::Write, desktop: LinkWish::Remove });
        assert_eq!(link_plan(InstallerFlow::Repair, false, true).desktop, LinkWish::Write);
        for flow in [InstallerFlow::Update, InstallerFlow::Older] {
            let kept = link_plan(flow, false, true);
            assert_eq!(kept, LinkPlan { start_menu: LinkWish::Keep, desktop: LinkWish::Keep }, "{flow:?}: never asked");
        }
    }

    #[test]
    fn the_commit_step_names_what_the_run_does_to_the_shortcuts() {
        let flow_plan = |flow, start, desktop| (flow, link_plan(flow, start, desktop));
        let (flow, plan) = flow_plan(InstallerFlow::Install, true, false);
        assert_eq!(commit_step(flow, plan, false), ProgressStep::Shortcuts);
        let (flow, plan) = flow_plan(InstallerFlow::Install, false, false);
        assert_eq!(commit_step(flow, plan, false), ProgressStep::Placing);
        let (flow, plan) = flow_plan(InstallerFlow::Repair, false, false);
        assert_eq!(commit_step(flow, plan, true), ProgressStep::ShortcutsUpdate, "a recorded one goes");
        let (flow, plan) = flow_plan(InstallerFlow::Update, false, false);
        assert_eq!(commit_step(flow, plan, true), ProgressStep::ShortcutsUpdate);
        assert_eq!(commit_step(flow, plan, false), ProgressStep::Placing);
        assert!([ProgressStep::Shortcuts, ProgressStep::ShortcutsUpdate, ProgressStep::Placing].iter().all(|step| step.commits()));
    }
}
