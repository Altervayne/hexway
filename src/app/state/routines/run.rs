//! The routine runner, wired, and a quick command run on its own: a run
//! starts from Start (once any ask is answered), each launch it asks for goes
//! to the launcher with its ticket, each action runs through the one
//! dispatcher, and every outcome, exit code, timer tick and chip answer goes
//! back in. After each input the one timer is set to when the runner next
//! wants waking, the launcher learns which run is live, the chip shows the
//! run, and Start's routine tile its progress. A quick command's launch is
//! watched the same way, and a failure shows as a notice on the chip. Nothing
//! here moves the focus: a step's own window may take it, Hexway never does.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::launch_serve::StepLaunch;
use super::plan::{plan_of, work_of};
use super::super::run_words::{command_failed, declined};
use super::super::timers::ROUTINE_TIMER;
use crate::app::routine::{Answer, Effect, LaunchReport, StepWork, Ticket};
use crate::config::TileTarget;
use crate::ui::copy::Phrase;
use crate::ui::{RunChipAction, WidgetAction};

/// Why a routine Start shows does not run: the reader set it aside, and
/// said why when it read the file.
pub(in crate::app::state) const UNUSABLE_STEP: &str =
    "one of its steps in settings.ini is not usable; the warning for that line says why";

/// How long a hidden quick command's exit code is waited for; past it, the
/// run counts as started.
const COMMAND_WATCH: Duration = Duration::from_secs(15);

impl AppState {
    /// Start the routine with `id`, from the bar Start opened on. A routine
    /// already running carries on, and its chip pulses.
    pub(in crate::app::state) fn start_routine(&mut self, id: &str) {
        if self.refuses_while_updating() {
            return;
        }
        let records = self.settings.session.store().start();
        let Some(routine) = records.routines().iter().find(|routine| routine.id == id) else {
            return;
        };
        let (routine, commands) = (routine.clone(), records.commands().to_vec());
        if self.waits_for_apps(&routine, &commands) {
            self.after_runner_input(Vec::new());
            return;
        }
        self.start_routine_now(id);
    }

    /// Start the routine with `id` with what is known now, unless what its
    /// steps run now is not trusted: then it asks again.
    pub(in crate::app::state) fn start_routine_now(&mut self, id: &str) {
        if self.refuses_while_updating() || self.asks_as_it_starts(id) {
            return;
        }
        let records = self.settings.session.store().start();
        let Some(routine) = records.routines().iter().find(|routine| routine.id == id) else {
            return;
        };
        let apps = &self.apps;
        let list = apps.list();
        let hives = self.settings.session.store().hives();
        let own = self.own_runs_of(routine, None);
        let Some(plan) = plan_of(routine, records.commands(), hives, &own, (list, self.modules.others()), &|name| {
            apps.app_name(name)
        }) else {
            eprintln!("hexway: {} did not run: {UNUSABLE_STEP}", routine.name);
            return;
        };
        let now = Instant::now();
        let held = self.runs.runner.is_starting(id);
        if !self.runs.runner.is_running() {
            self.begin_run_windows();
        }
        if held {
            self.runs.apps_wait = None;
        }
        let effects = self.runs.runner.start(plan, now).unwrap_or_default();
        self.after_runner_input(effects);
    }

    /// A routine step's launch reported.
    pub(in crate::app::state) fn on_step_report(&mut self, ticket: Ticket, report: LaunchReport) {
        let effects = self.runs.runner.on_launch(ticket, report, Instant::now());
        self.after_runner_input(effects);
    }

    /// A quick command run on its own failed, or its hidden run ended badly:
    /// the chip says so, taking no focus. One that started says nothing.
    pub(in crate::app::state) fn on_command_report(&mut self, label: &str, report: LaunchReport) {
        let reason = match report {
            LaunchReport::Started | LaunchReport::Watching => return,
            LaunchReport::Declined => declined(),
            LaunchReport::Failed(reason) => reason,
        };
        let english = reason.render(crate::locale::Catalog::english());
        eprintln!("hexway: {label} failed: {english}");
        let line = command_failed(label, reason);
        self.runs
            .runner
            .notify(Phrase::verbatim(label), line, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Run a quick command on its own: a launch, watched so a failure, or a
    /// hidden run's exit code that is not 0, shows on the chip; or a Hexway
    /// action. A search never gets here: Start types it itself.
    pub(in crate::app::state) fn run_quick_command(&mut self, target: &TileTarget, label: &str) {
        let TileTarget::Command(id) = target else {
            return;
        };
        let records = self.settings.session.store().start();
        let Some(command) = records.commands().iter().find(|command| command.id == *id) else {
            eprintln!("hexway: {label} is no longer in settings.ini; nothing ran");
            return;
        };
        let work = work_of(&command.run);
        // Refused before it counts as one of the last things run.
        if matches!(&work, StepWork::Action(action) if self.refuses(action.needs())) {
            return;
        }
        self.runs.history.record(target.clone());
        match work {
            StepWork::Launch {
                request,
                watch_exit,
            } => {
                let watch = StepLaunch {
                    ticket: None,
                    watch_exit,
                    timeout: COMMAND_WATCH,
                };
                self.request_step_launch(label, request, watch);
            }
            StepWork::Action(action) => self.dispatch_action(WidgetAction::RunQuickAction(action)),
            StepWork::Wait(_) | StepWork::Hive(_) => {}
            StepWork::Unavailable(reason) | StepWork::NotAdded(reason) => {
                let reason = reason.render(crate::locale::Catalog::english());
                eprintln!("hexway: {label} did not run: {reason}");
            }
        }
    }

    /// A watched hidden run ended, or outlived its step.
    pub(in crate::app::state) fn on_step_exit(&mut self, ticket: Ticket, code: Option<i32>) {
        let effects = self.runs.runner.on_exit(ticket, code, Instant::now());
        self.after_runner_input(effects);
    }

    /// The runner's timer fired.
    pub(in crate::app::state) fn on_routine_timer(&mut self) {
        self.host.handle().stop_timer(ROUTINE_TIMER);
        self.start_routine_waiting_for_apps(false);
        let effects = self.runs.runner.tick(Instant::now());
        self.after_runner_input(effects);
    }

    /// A chip button: Stop, Retry or Skip.
    pub(in crate::app::state) fn answer_run(&mut self, action: RunChipAction) {
        let answer = match action {
            RunChipAction::Stop => {
                // A run held for the apps list never starts once stopped.
                self.runs.apps_wait = None;
                Answer::Stop
            }
            RunChipAction::Retry => Answer::Retry,
            RunChipAction::Skip => Answer::Skip,
            RunChipAction::Close
            | RunChipAction::Undo
            | RunChipAction::KeepOff
            | RunChipAction::RetryBluetooth
            | RunChipAction::HideTaskbar
            | RunChipAction::SwitchTo
            | RunChipAction::RemoveFromList
            | RunChipAction::ColourHistory
            | RunChipAction::History
            | RunChipAction::Keyboard
            | RunChipAction::ModuleCard(_) => return,
        };
        let effects = self.runs.runner.on_answer(answer, Instant::now());
        self.after_runner_input(effects);
    }

    /// Carry out what the runner asked, then bring the timer, the launcher,
    /// the chip and Start's tile in line with it.
    pub(in crate::app::state) fn after_runner_input(&mut self, effects: Vec<Effect>) {
        let mut pending = effects;
        while !pending.is_empty() {
            let mut next = Vec::new();
            self.runs.live.set(self.runs.runner.live_ticket());
            for effect in pending {
                match effect {
                    Effect::Launch {
                        ticket,
                        label,
                        request,
                        watch_exit,
                        timeout,
                    } => {
                        let step = StepLaunch {
                            ticket: Some(ticket),
                            watch_exit,
                            timeout,
                        };
                        let label = label.render(self.catalog());
                        self.request_step_launch(&label, request, step);
                    }
                    Effect::Action { ticket, action } => {
                        self.dispatch_action(WidgetAction::RunQuickAction(action));
                        next.extend(self.runs.runner.on_action_done(ticket, Instant::now()));
                    }
                    Effect::Hive { ticket, hive } => {
                        self.bring_routine_hive(&hive);
                        next.extend(self.runs.runner.on_action_done(ticket, Instant::now()));
                    }
                    window_effect => next.extend(self.on_window_effect(window_effect)),
                }
            }
            pending = next;
        }
        self.runs.live.set(self.runs.runner.live_ticket());
        self.after_rebuild_input();
        self.arm_routine_timer();
        self.sync_run_chip();
        let progress = self.runs.runner.progress();
        if self.start.start.set_routine_progress(progress) && self.start.visible {
            self.start.handle.invalidate_all();
        }
        self.follow_record_run();
    }

    /// Wake the runner when it next wants waking, or not at all.
    fn arm_routine_timer(&mut self) {
        let now = Instant::now();
        let host = self.host.handle();
        let wake = match (self.runs.runner.next_wake(now), self.apps_wait_due()) {
            (Some(runner), Some(apps)) => Some(runner.min(apps)),
            (runner, apps) => runner.or(apps),
        };
        match wake {
            Some(at) => {
                let wait = at
                    .saturating_duration_since(now)
                    .max(Duration::from_millis(10));
                if host.start_interval_timer(ROUTINE_TIMER, wait).is_err() {
                    eprintln!("hexway: the routine's timer could not be set");
                }
            }
            None => host.stop_timer(ROUTINE_TIMER),
        }
    }
}
