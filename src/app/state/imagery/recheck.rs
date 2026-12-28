//! Checking icons drawn from the icon pack against their sources, in the
//! background. Each icon drawn from the pack is checked once a run on the
//! recheck lane (`lane`, `lane_work`): its stamp first (`stamps`), and only
//! when the stamp changed or its weekly full check is due, its icon read
//! again in full. The same pixels only update the pack; other pixels replace
//! the icon in place, so it never goes blank. The lane also serves the jobs
//! of sources noted as slow, so they never hold up a shell lane; those are
//! asks someone waits on, served as soon as they come. The rechecks yield at
//! sign-in: they go out only once the apps list has landed, since a
//! shortcut app's stamp needs its target, and `RECHECK_DELAY` after the
//! first frame, whichever is later. A list that could not be read counts as
//! landed. A list that neither lands nor fails holds back the apps'
//! rechecks only: `LIST_CEILING` after the first frame, the files' and the
//! jump list locations' go out.

// Submodules.
mod lane;
#[cfg(test)]
mod lane_tests;
mod lane_work;
#[cfg(test)]
mod recheck_tests;
#[cfg(test)]
mod reask_tests;
mod stamps;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::icon_trace::{self, tally};
use super::super::imagery_work::ImageryWork;
pub(in crate::app::state) use lane::{RecheckLane, is_slow_source};
pub(in crate::app::state) use lane_work::{FullWhy, RECHECK_NAME, RecheckJob, Rechecked, StoredCheck, Verdict, spawn_recheck_lane};
pub(in crate::app::state) use stamps::{NO_STAMP, answer_stamp, stamp_of};
#[cfg(test)]
use stamps::{PackageNames, StampOf, read_stamp};
use crate::platform::IconSource;

/// How long after the first frame the rechecks may go out.
const RECHECK_DELAY: Duration = Duration::from_secs(10);

/// How long after the first frame the files' rechecks go out, whether or
/// not the apps list landed.
const LIST_CEILING: Duration = Duration::from_secs(60);

/// How long after the first frame the icon trace sums up, by which time the
/// rechecks have gone out.
const SUMMARY_DELAY: Duration = Duration::from_secs(90);

/// Which rechecks may go out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::app::state) enum RecheckReach {
    #[default]
    Nothing,
    /// The files' and the jump list locations', not the apps'.
    Files,
    All,
}

impl RecheckReach {
    /// Whether the recheck of `work` may go out.
    pub(in crate::app::state) fn allows(self, work: &ImageryWork) -> bool {
        match self {
            RecheckReach::Nothing => false,
            RecheckReach::Files => matches!(work, ImageryWork::Icon { source: IconSource::Path(_) | IconSource::File(_) | IconSource::Jump(_), .. }),
            RecheckReach::All => true,
        }
    }
}

/// When the rechecks may go out.
#[derive(Default)]
pub(in crate::app::state) struct RecheckGate {
    first_frame: Option<Instant>,
    apps_landed: bool,
    reach: RecheckReach,
    summarized: bool,
}

impl RecheckGate {
    /// Whether the icon trace's summary is due at `now`: once, `SUMMARY_DELAY`
    /// after the first frame.
    pub(in crate::app::state) fn summary_due(&mut self, now: Instant) -> bool {
        let waited = self.first_frame.map(|at| now.saturating_duration_since(at));
        let due = !self.summarized && waited.is_some_and(|waited| waited >= SUMMARY_DELAY);
        self.summarized |= due;
        due
    }

    /// The first frame was drawn at `at`.
    pub(in crate::app::state) fn first_frame(&mut self, at: Instant) {
        self.first_frame.get_or_insert(at);
    }

    /// The apps list landed, or could not be read.
    pub(in crate::app::state) fn apps_landed(&mut self) {
        self.apps_landed = true;
    }

    /// Which rechecks may go out at `now`. It never narrows.
    pub(in crate::app::state) fn reach(&mut self, now: Instant) -> RecheckReach {
        let waited = self.first_frame.map(|at| now.saturating_duration_since(at));
        let reach = match waited {
            Some(waited) if self.apps_landed && waited >= RECHECK_DELAY => RecheckReach::All,
            Some(waited) if waited >= LIST_CEILING => RecheckReach::Files,
            _ => RecheckReach::Nothing,
        };
        self.reach = self.reach.max(reach);
        self.reach
    }
}

impl AppState {
    /// The bars drew their first frames now.
    pub(in crate::app::state) fn note_first_frame_for_rechecks(&mut self) {
        self.icons.rechecks.first_frame(Instant::now());
    }

    /// Let the rechecks the gate opened to go out; checked on the clock's
    /// tick.
    pub(in crate::app::state) fn tick_icon_rechecks(&mut self) {
        let now = Instant::now();
        if icon_trace::is_on() && self.icons.rechecks.summary_due(now) {
            tally::summarize();
        }
        let reach = self.icons.rechecks.reach(now);
        if reach == RecheckReach::Nothing {
            return;
        }
        if let Some(imagery) = &mut self.workers.imagery {
            imagery.open_rechecks(reach);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LIST_CEILING, RECHECK_DELAY, RecheckGate, RecheckReach};
    use crate::app::state::imagery_work::ImageryWork;
    use crate::jump::JumpIcon;
    use crate::platform::{IconPass, IconSource};
    use std::time::{Duration, Instant};

    #[test]
    fn the_rechecks_go_out_once_the_apps_landed_and_ten_seconds_after_the_first_frame() {
        assert_eq!(RECHECK_DELAY, Duration::from_secs(10));
        let first = Instant::now();
        let at = |seconds| first + Duration::from_secs(seconds);
        let mut gate = RecheckGate::default();
        assert_eq!(gate.reach(at(600)), RecheckReach::Nothing, "no frame drawn yet");
        gate.first_frame(first);
        assert_eq!(gate.reach(at(30)), RecheckReach::Nothing, "the apps have not landed");
        let mut gate = RecheckGate::default();
        gate.first_frame(first);
        gate.first_frame(at(5));
        gate.apps_landed();
        assert_eq!(gate.reach(at(9)), RecheckReach::Nothing, "the apps landed early: the delay still holds");
        assert_eq!(gate.reach(at(10)), RecheckReach::All, "timed from the first frame, not a later one");
        assert_eq!(gate.reach(at(5)), RecheckReach::All, "open, it stays open");
        let mut late = RecheckGate::default();
        late.first_frame(first);
        assert_eq!(late.reach(at(25)), RecheckReach::Nothing);
        late.apps_landed();
        assert_eq!(late.reach(at(25)), RecheckReach::All, "the apps landed late: open at once");
    }

    #[test]
    fn a_list_that_never_lands_lets_the_files_rechecks_out_at_the_ceiling() {
        let first = Instant::now();
        let mut gate = RecheckGate::default();
        gate.first_frame(first);
        assert_eq!(gate.reach(first + LIST_CEILING - Duration::from_millis(1)), RecheckReach::Nothing);
        let reach = gate.reach(first + LIST_CEILING);
        assert_eq!(reach, RecheckReach::Files);
        let icon = |source| ImageryWork::Icon { source, pixels: 24, pass: IconPass::Full, link_target: None };
        assert!(reach.allows(&icon(IconSource::Path(r"C:\tool.exe".into()))));
        assert!(reach.allows(&icon(IconSource::Jump(JumpIcon::Location { path: r"C:\a.dll".into(), index: 0 }))));
        assert!(!reach.allows(&icon(IconSource::App("Contoso.Tool".into()))), "an app waits for the list");
        gate.apps_landed();
        assert_eq!(gate.reach(first + LIST_CEILING), RecheckReach::All);
    }
}
