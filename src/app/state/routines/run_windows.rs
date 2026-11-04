//! A routine's windows, wired: the step waiting for its window takes only a
//! window that appears after it began (one may appear before word that its
//! launch started) or one of the process its launch started, re-tested as
//! their apps and titles arrive; a window the person brings forward is never
//! taken, and a window the run already took is never taken twice. `if_open`
//! is answered from the windows open now. At the end, the run's window comes
//! forward only if no window the run did not take came forward while it ran,
//! so it never covers one the person opened or turned to. During a hive's
//! rebuild, each window a step takes is bound to that step's member.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::candidates_of;
use super::placement::{PendingPlacement, Settling};
use crate::app::hives::rebuild_steps::member_of_claim;
use crate::app::routine::{Effect, FoundWindow, Ticket};
use crate::app::windows::finish_rules::taken_over;
use crate::app::windows::identity::program_path;
use crate::app::windows::matcher::{StepMatcher, WindowFacts, adopts};
use crate::app::windows::model::WindowEntry;
use crate::app::windows::restore_check::restore_watch;
use crate::platform::{ForeignWindow, active_monitor, bring_forward};

/// The step waiting for its window.
pub(in crate::app::state) struct WindowWait {
    ticket: Ticket,
    matcher: StepMatcher,
    /// Windows seen after this serial appeared after the step began.
    since_serial: u64,
    /// The process the step's launch started, once known.
    launched: Option<u32>,
}

/// What the UI thread keeps of a run's windows.
#[derive(Default)]
pub(in crate::app::state) struct RunWindows {
    pub(in crate::app::state) wait: Option<WindowWait>,
    /// Windows the run's steps took.
    pub(in crate::app::state) claimed: Vec<ForeignWindow>,
    /// Windows that came forward while the run ran.
    pub(in crate::app::state) came_forward: Vec<(isize, Instant)>,
    /// The window in front when the run began (before Start, when Start
    /// started it), and when the run began.
    pub(in crate::app::state) returned_to: Option<isize>,
    pub(in crate::app::state) started: Option<Instant>,
    /// The screen the run began from, by device name.
    pub(in crate::app::state) active_screen: Option<String>,
    /// Placements out on the arranger.
    pub(in crate::app::state) placing: Vec<PendingPlacement>,
    /// Placed windows to look at once more, kept across runs.
    pub(in crate::app::state) settling: Vec<Settling>,
}

/// What the matcher knows of `entry`.
pub(in crate::app::state) fn facts_of(entry: &WindowEntry) -> WindowFacts<'_> {
    let identity = entry.identity.as_ref();
    WindowFacts {
        app_user_model_id: identity.and_then(|identity| identity.app_user_model_id.as_deref()),
        image_path: program_path(entry),
        class: &entry.reading.class_name,
        title: &entry.reading.title,
        explorer_folder: identity.and_then(|identity| identity.explorer_folder.as_deref()),
        process_id: entry.window().process_id(),
    }
}

impl AppState {
    /// A run began: nothing is claimed, and what is open now was open before.
    pub(in crate::app::state) fn begin_run_windows(&mut self) {
        let settling = std::mem::take(&mut self.runs.windows.settling);
        self.runs.windows = RunWindows {
            returned_to: self.windows.model.active().map(|entry| entry.bits()),
            started: Some(Instant::now()),
            active_screen: active_monitor().map(|monitor| monitor.device_name),
            settling,
            ..RunWindows::default()
        };
    }

    /// Carry out a window effect of the runner; returns what the runner asks
    /// next.
    pub(in crate::app::state) fn on_window_effect(&mut self, effect: Effect) -> Vec<Effect> {
        match effect {
            Effect::WatchWindows { ticket, matcher } => {
                let open =
                    self.open_window_of(&matcher, |matcher, facts| matcher.names_app(facts, None));
                if open.is_some() {
                    self.runs.runner.note_open_existed(ticket);
                }
                self.runs.windows.wait = Some(WindowWait {
                    ticket,
                    matcher,
                    since_serial: self.windows.model.last_serial(),
                    launched: None,
                });
                Vec::new()
            }
            Effect::FindOpen { ticket, matcher } => {
                let open =
                    self.open_window_of(&matcher, |matcher, facts| matcher.matches(facts, None));
                if let Some(found) = open {
                    self.runs.windows.claimed.push(found.window);
                    self.bind_rebuild_claim(found.window);
                }
                self.runs
                    .runner
                    .on_open_window(ticket, open, Instant::now())
            }
            Effect::Place {
                ticket,
                label,
                window,
                place,
            } => self.place_step_window(ticket, &label, window, &place),
            // A rebuild ends in its hive coming forward, not in a step's window.
            Effect::FinishOn(_) if self.hives.rebuild.is_some() => Vec::new(),
            Effect::FinishOn(found) => {
                let alive = self
                    .windows
                    .model
                    .entry_of(found.window)
                    .is_some_and(|entry| entry.generation == found.generation);
                let windows = &self.runs.windows;
                let claimed: Vec<isize> =
                    windows.claimed.iter().map(|window| window.bits()).collect();
                let started = windows.started.unwrap_or_else(Instant::now);
                let person = taken_over(
                    &windows.came_forward,
                    &claimed,
                    windows.returned_to,
                    started,
                );
                if alive && !person {
                    // An elevated window left minimized is looked at again, as after a click.
                    let activation = bring_forward(found.window);
                    if let Some(switched) = restore_watch(activation) {
                        self.watch_restore(found.window, switched);
                    }
                }
                Vec::new()
            }
            Effect::Launch { .. } | Effect::Action { .. } | Effect::Hive { .. } => Vec::new(),
        }
    }

    /// The listed window of the step's app used most lately, unclaimed.
    fn open_window_of(
        &self,
        matcher: &StepMatcher,
        test: impl Fn(&StepMatcher, &WindowFacts<'_>) -> bool,
    ) -> Option<FoundWindow> {
        self.windows
            .model
            .entries()
            .iter()
            .filter(|entry| self.switchable(entry))
            .filter(|entry| !self.runs.windows.claimed.contains(&entry.window()))
            .filter(|entry| test(matcher, &facts_of(entry)))
            .max_by_key(|entry| entry.last_active)
            .map(|entry| FoundWindow {
                window: entry.window(),
                generation: entry.generation,
            })
    }

    /// A step's launch started process `process_id`.
    pub(in crate::app::state) fn note_step_process(&mut self, ticket: Ticket, process_id: u32) {
        if let Some(wait) = self
            .runs
            .windows
            .wait
            .as_mut()
            .filter(|wait| wait.ticket == ticket)
        {
            wait.launched = Some(process_id);
        }
    }

    /// Windows changed, or their facts arrived: the waiting step takes the
    /// first new window that matches, and windows that came forward are seen.
    pub(in crate::app::state) fn check_window_wait(&mut self, came_forward: &[isize]) {
        let live = self.runs.runner.live_ticket();
        if live.is_some() {
            let now = Instant::now();
            let seen = came_forward.iter().map(|bits| (*bits, now));
            self.runs.windows.came_forward.extend(seen);
        }
        let Some(wait) = &self.runs.windows.wait else {
            return;
        };
        if live != Some(wait.ticket) {
            self.runs.windows.wait = None;
            return;
        }
        let claimed = &self.runs.windows.claimed;
        let may_take = |entry: &&WindowEntry| {
            let adoptable = adopts(entry.serial, wait.since_serial, entry.window().process_id(), wait.launched);
            waiting_may_take(entry.is_listed(), entry.held, claimed.contains(&entry.window()), adoptable)
        };
        let entries = self.windows.model.entries();
        let Some(entry) = entries
            .iter()
            .filter(may_take)
            .find(|entry| wait.matcher.matches(&facts_of(entry), wait.launched))
        else {
            return;
        };
        let found = FoundWindow {
            window: entry.window(),
            generation: entry.generation,
        };
        let ticket = wait.ticket;
        self.runs.windows.claimed.push(found.window);
        self.bind_rebuild_claim(found.window);
        self.runs.windows.wait = None;
        let effects = self
            .runs
            .runner
            .on_window_found(ticket, found, Instant::now());
        self.after_runner_input(effects);
    }

    /// A window the run claimed: during a rebuild, it is the member of the
    /// step that claimed it, whatever its place.
    fn bind_rebuild_claim(&mut self, window: ForeignWindow) {
        let Some(waiting) = self.hives.rebuild.as_ref().filter(|waiting| !waiting.asking) else {
            return;
        };
        let Some(member) = member_of_claim(&waiting.members, self.runs.runner.current_index()).map(str::to_owned) else {
            return;
        };
        let hive = waiting.hive.clone();
        let candidates = candidates_of(&self.windows.model, &self.windows.net);
        if let Some(candidate) = candidates.iter().find(|candidate| candidate.window == window) {
            self.hives.bindings.rebind(&hive, &member, candidate);
        }
    }
}

/// Whether the waiting step may take a window: listed, not held by a drag,
/// not claimed by the run already, and adoptable (new since the step began,
/// or of the process its launch started).
fn waiting_may_take(listed: bool, held: bool, claimed: bool, adoptable: bool) -> bool {
    listed && !held && !claimed && adoptable
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::waiting_may_take;

    #[test]
    fn the_waiting_step_takes_only_a_listed_unheld_unclaimed_adoptable_window() {
        for listed in [false, true] {
            for held in [false, true] {
                for claimed in [false, true] {
                    for adoptable in [false, true] {
                        let wanted = listed && !held && !claimed && adoptable;
                        assert_eq!(waiting_may_take(listed, held, claimed, adoptable), wanted);
                    }
                }
            }
        }
        assert!(!waiting_may_take(true, false, true, true), "a member the hive holds, pre-claimed, is never taken");
    }
}
