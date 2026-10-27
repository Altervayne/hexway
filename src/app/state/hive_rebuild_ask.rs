//! A rebuild's ask: a rebuild routine not trusted on this machine asks in
//! Start, opened from the bar the hive was clicked on (else the main bar),
//! before anything moves. Trust or Run once runs the rebuild, never the
//! whole routine. Cancel (its button, Esc, Alt+F4) arranges the open members
//! only; Start going away because the person went elsewhere does nothing at
//! all, since they chose another window.

// -- Crate Imports --
use super::AppState;
use super::start_close::StartClose;
use crate::config::TileTarget;
use crate::platform::WindowHandle;
use crate::ui::{StartAnchor, StartRun};

impl AppState {
    /// The ask for a rebuild was answered: run the rebuild, not the whole
    /// routine. Returns whether `run` was a rebuild's.
    pub(super) fn rebuild_answered(&mut self, run: &StartRun) -> bool {
        let Some(waiting) = self.hives.rebuild.clone().filter(|waiting| waiting.asking) else {
            return false;
        };
        let StartRun::Command {
            target: TileTarget::Routine(id),
            ..
        } = run
        else {
            return false;
        };
        if *id != waiting.routine {
            return false;
        }
        self.hives.rebuild = None;
        self.close_start(StartClose::HandOver);
        let Some(hive) = self.hive_named(&waiting.hive) else {
            return true;
        };
        match self.rebuild_plan(&hive, &waiting.routine) {
            Some(plan) => self.start_rebuild(&hive, waiting.mode, waiting.routine, plan),
            None => self.bring_hive_forward(&hive.id, waiting.mode),
        }
        true
    }

    /// The ask of `run` was cancelled: when it was a rebuild's, the hive
    /// arranges its open members.
    pub(super) fn ask_cancelled(&mut self, run: &StartRun) {
        let rebuilds = self.hives.rebuild.as_ref().is_some_and(|waiting| {
            waiting.asking
                && matches!(run, StartRun::Command { target: TileTarget::Routine(id), .. } if *id == waiting.routine)
        });
        if rebuilds {
            self.rebuild_ask_ended(AskEnd::Cancelled);
        }
    }

    /// A rebuild's ask went away unanswered, as `end` says.
    pub(super) fn rebuild_ask_ended(&mut self, end: AskEnd) {
        let Some(waiting) = self.hives.rebuild.clone().filter(|waiting| waiting.asking) else {
            return;
        };
        self.hives.rebuild = None;
        match after_ask(end) {
            AfterAsk::ArrangeOpenMembers => {
                self.close_start(StartClose::HandOver);
                self.bring_hive_forward(&waiting.hive, waiting.mode);
            }
            AfterAsk::Nothing => {}
        }
    }

    /// The bar Start opens from for an ask, and the anchor on it: `bar`, else
    /// the main bar.
    pub(super) fn start_anchor(
        &self,
        bar: Option<WindowHandle>,
    ) -> Option<(WindowHandle, StartAnchor)> {
        let main = self.main_bar_device();
        let instance = self
            .bars
            .iter()
            .find(|instance| Some(instance.handle) == bar)
            .or_else(|| {
                self.bars
                    .iter()
                    .find(|instance| Some(&instance.monitor_device_name) == main.as_ref())
            })
            .or_else(|| self.bars.first())?;
        Some((instance.handle, instance.bar.start_button_anchor()?))
    }
}

/// How a rebuild's ask went away unanswered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AskEnd {
    /// Its Cancel, Esc, or Alt+F4: no to the rebuild only.
    Cancelled,
    /// Start went away because the person clicked or switched elsewhere.
    Dismissed,
}

/// What the hive does once its rebuild's ask went away unanswered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AfterAsk {
    /// Bring the hive forward with the members already open.
    ArrangeOpenMembers,
    /// Nothing moves: the person chose another window.
    Nothing,
}

/// What follows an ask that ended as `end` says.
pub(super) fn after_ask(end: AskEnd) -> AfterAsk {
    match end {
        AskEnd::Cancelled => AfterAsk::ArrangeOpenMembers,
        AskEnd::Dismissed => AfterAsk::Nothing,
    }
}
