//! One run of Setup as the first page and the facts decide it, the steps its
//! progress line names, what writing its shortcuts came to, and how it ended.

// -- Crate Imports --
use super::link_plan::LinkPlan;
use super::sign_in::SignIn;
use crate::config::VersionChange;
use crate::ui::{FinishCase, FolderRefusal, InstallerFlow, LinksMissing, ProgressStep, RunFailure};

/// One run of Setup.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct InstallJob {
    pub(super) flow: InstallerFlow,
    /// A Hexway runs now: it quits for the swap and opens again after.
    pub(super) running: bool,
    /// Hexway itself started Setup for this update: nobody chose on a first
    /// page, a running Hexway is never ended, and the new one opens at the
    /// end, watched until it has started.
    pub(super) update: bool,
    pub(super) version_change: Option<VersionChange>,
    pub(super) sign_in: SignIn,
    pub(super) links: LinkPlan,
    /// The step the progress line names from the commit point.
    pub(super) commit: ProgressStep,
    /// A fresh install found settings from before.
    pub(super) settings_found: bool,
}

impl InstallJob {
    /// The steps the progress line names, in order.
    pub(super) fn steps(&self) -> Vec<ProgressStep> {
        if self.running {
            vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Close, self.commit, ProgressStep::Reopen]
        } else {
            vec![ProgressStep::Check, ProgressStep::Copy, self.commit]
        }
    }
}

/// What writing the shortcuts came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LinksWritten {
    pub(super) missing: LinksMissing,
    /// A Start menu entry of Hexway's is there now.
    pub(super) start_entry: bool,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum RunEnd {
    Finished(FinishCase),
    /// The person stopped it; everything was put back.
    Cancelled,
    /// The person gave up after a failure; everything was put back.
    Stopped,
    /// A failure Try again cannot help; everything was put back.
    Failed(RunFailure),
    /// The new version did not start and the old one is back, opened again
    /// unless Windows refused.
    WentBack { opened: bool },
    /// The folder cannot hold Hexway; nothing was written in it.
    Refused(FolderRefusal),
}
