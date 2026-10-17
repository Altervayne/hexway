//! A hive that reopens its closed members: a request for it runs only the
//! steps of its rebuild routine that name a closed member of that hive, in
//! routine order, then arranges the hive. The routine asks as it would
//! anywhere: one not trusted on this machine, or with a step that asks every
//! time, asks in Start before anything moves. A rebuild never pauses: every
//! failure counts as Skip, and the hive arranges what opened. Its windows go
//! where the hive keeps them, never where the steps say. An open lead comes
//! forward at the request; "Only this hive" minimizes the rest only once the
//! rebuild ends, and only while the person has not chosen another window
//! meanwhile, in which case the hive lands behind it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hive_state::{candidates_of, expanded_path};
use super::hive_words::SUGGESTED_NAME;
use super::routines::plan::plan_of;
use super::start_lifecycle::StartSource;
use crate::app::routine::RunPlan;
use crate::app::windows::matcher::StepMatcher;
use crate::config::{HiveMode, HiveRecord, OnFailure, TileTarget};
use crate::platform::WindowHandle;
use crate::ui::StartRun;

/// A rebuild under way, or waiting for its ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RebuildWaiting {
    pub(super) hive: String,
    pub(super) mode: HiveMode,
    pub(super) routine: String,
    /// Waiting for the person to answer the ask in Start.
    pub(super) asking: bool,
}

impl AppState {
    /// A request for `hive` in `mode`: when it reopens closed members and
    /// some are closed, start its rebuild, asking first from `bar`'s Start
    /// when the routine would ask on its own: not trusted, or a step that
    /// asks every time. Returns whether a rebuild took the request.
    pub(super) fn begin_rebuild(
        &mut self,
        bar: Option<WindowHandle>,
        hive: &HiveRecord,
        mode: HiveMode,
    ) -> bool {
        let Some(routine) = hive.rebuild.clone().filter(|_| hive.reopens()) else {
            return false;
        };
        if self.runs.runner.is_running() {
            return false;
        }
        let Some(plan) = self.rebuild_plan(hive, &routine) else {
            return false;
        };
        let name = self
            .settings
            .session
            .store()
            .start()
            .routines()
            .iter()
            .find(|record| record.id == routine)
            .map_or_else(
                || hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
                |record| record.name.clone(),
            );
        let run = StartRun::Command {
            target: TileTarget::Routine(routine.clone()),
            label: name,
        };
        if self.ask_before(&run).is_none() {
            self.start_rebuild(hive, mode, routine, plan);
            return true;
        }
        let Some((window, anchor)) = self.start_anchor(bar) else {
            return false;
        };
        self.hives.rebuild = Some(RebuildWaiting {
            hive: hive.id.clone(),
            mode,
            routine,
            asking: true,
        });
        if !self.start.visible {
            self.open_start(StartSource::Bar { window, anchor });
        }
        self.run_or_ask(run);
        true
    }

    /// The steps of `routine` that reopen `hive`'s closed members, each
    /// skipping on failure and waiting for its member's window; `None` when
    /// no closed member has one.
    pub(super) fn rebuild_plan(&self, hive: &HiveRecord, routine: &str) -> Option<RunPlan> {
        let closed: Vec<String> = {
            let candidates = candidates_of(&self.windows.model);
            self.hives
                .bindings
                .tentative(hive, &candidates, &expanded_path)
                .into_iter()
                .zip(&hive.members)
                .filter(|((_, at), member)| at.is_none() && member.is_usable())
                .map(|((id, _), _)| format!("hive_member.{}.{id}", hive.id))
                .collect()
        };
        let records = self.settings.session.store().start();
        let record = records
            .routines()
            .iter()
            .find(|record| record.id == routine)?;
        let apps = &self.apps;
        let hives = self.settings.session.store().hives();
        let mut plan = plan_of(record, records.commands(), hives, apps.list(), &|name| {
            apps.app_name(name)
        })?;
        let mut steps = Vec::new();
        for (step, planned) in record.steps.iter().zip(plan.steps) {
            let Some(member) = step
                .member
                .as_ref()
                .filter(|member| closed.contains(member))
            else {
                continue;
            };
            let mut planned = planned;
            planned.on_failure = OnFailure::Skip;
            if let Some(window) = planned.window.as_mut() {
                window.place = None;
                if window.matcher.written.is_empty() {
                    let id = member.rsplit('.').next().unwrap_or_default();
                    if let Some(matcher) = hive
                        .members
                        .iter()
                        .find(|known| known.id == id)
                        .and_then(|known| known.matcher.clone())
                    {
                        window.matcher = StepMatcher {
                            written: matcher,
                            derived: Default::default(),
                        };
                    }
                }
            }
            steps.push(planned);
        }
        if steps.is_empty() {
            return None;
        }
        plan.steps = steps;
        plan.finish_on = None;
        Some(plan)
    }

    /// Run the rebuild `plan` of `hive`: its open lead comes forward first.
    pub(super) fn start_rebuild(
        &mut self,
        hive: &HiveRecord,
        mode: HiveMode,
        routine: String,
        plan: RunPlan,
    ) {
        let lead = {
            let candidates = candidates_of(&self.windows.model);
            let bound = self.hives.bindings.bind(hive, &candidates, &expanded_path);
            hive.lead_member().and_then(|lead| {
                bound
                    .iter()
                    .find(|(id, _)| *id == lead.id)
                    .and_then(|(_, at)| at.map(|at| candidates[at].window.bits()))
            })
        };
        if let Some(bits) = lead {
            self.activate_window(bits, None);
        }
        self.hives.rebuild = Some(RebuildWaiting {
            hive: hive.id.clone(),
            mode,
            routine,
            asking: false,
        });
        self.begin_run_windows();
        let effects = self
            .runs
            .runner
            .start(plan, Instant::now())
            .unwrap_or_default();
        self.after_runner_input(effects);
    }

    /// After any runner input: once a rebuild's run has ended, the hive is
    /// arranged, behind the window in use when the person chose one.
    pub(super) fn after_rebuild_input(&mut self) {
        let ended = self
            .hives
            .rebuild
            .as_ref()
            .is_some_and(|waiting| !waiting.asking)
            && !self.runs.runner.is_running();
        if !ended {
            return;
        }
        let Some(waiting) = self.hives.rebuild.take() else {
            return;
        };
        let quiet = self.person_took_over(&waiting.hive);
        self.bring_hive_forward_as(&waiting.hive, waiting.mode, quiet);
    }

    /// Whether, since the rebuild began, a window came forward that neither
    /// the run took nor the hive holds.
    fn person_took_over(&self, hive: &str) -> bool {
        let Some(hive) = self.hive_named(hive) else {
            return true;
        };
        let candidates = candidates_of(&self.windows.model);
        let members: Vec<isize> = self
            .hives
            .bindings
            .tentative(&hive, &candidates, &expanded_path)
            .iter()
            .filter_map(|(_, at)| at.map(|at| candidates[at].window.bits()))
            .collect();
        let windows = &self.runs.windows;
        windows.came_forward.iter().any(|(bits, _)| {
            !members.contains(bits)
                && !windows
                    .claimed
                    .iter()
                    .any(|claimed| claimed.bits() == *bits)
        })
    }
}
