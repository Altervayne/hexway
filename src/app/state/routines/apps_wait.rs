//! A routine started before the installed apps are known: a step opening an
//! app names its window by what the apps list says of it, and without the
//! list that step would know no window of its app, so it would open another
//! rather than use the one open. Such a run waits for the list, at most 2 s,
//! its chip saying it is starting, then starts with what is known. Another
//! routine started meanwhile is refused as during any run.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use crate::config::{CommandRecord, RoutineRecord, Runnable, StepRun, TileTarget};
use crate::ui::copy::routine_phrase;

/// How long a run waits for the installed apps.
const APPS_WAIT: Duration = Duration::from_secs(2);

impl AppState {
    /// Whether `routine` waits for the apps list before it starts; when it
    /// does, it starts once the list lands or the wait ends.
    pub(in crate::app::state) fn waits_for_apps(
        &mut self,
        routine: &RoutineRecord,
        commands: &[CommandRecord],
    ) -> bool {
        let known = self.apps.is_known();
        let busy = self.runs.runner.is_running() || self.runs.apps_wait.is_some();
        if known || busy || !opens_an_app(routine, commands) {
            return false;
        }
        let now = Instant::now();
        let until = now + APPS_WAIT;
        if !self
            .runs
            .runner
            .starting(&routine.id, routine_phrase(&routine.name), until, now)
        {
            return false;
        }
        self.begin_run_windows();
        self.runs.apps_wait = Some((routine.id.clone(), until));
        self.request_app_list();
        true
    }

    /// When the waiting run is due to start, if one waits.
    pub(in crate::app::state) fn apps_wait_due(&self) -> Option<Instant> {
        self.runs.apps_wait.as_ref().map(|(_, due)| *due)
    }

    /// The apps list landed, or the wait for it may have ended: the waiting
    /// run starts.
    pub(in crate::app::state) fn start_routine_waiting_for_apps(&mut self, landed: bool) {
        let due = self
            .apps_wait_due()
            .is_some_and(|due| landed || Instant::now() >= due);
        if !due {
            return;
        }
        if let Some((id, _)) = self.runs.apps_wait.take() {
            self.start_routine_now(&id);
        }
    }
}

/// Whether a step of `routine` opens an installed app, itself or through the
/// command it names.
fn opens_an_app(routine: &RoutineRecord, commands: &[CommandRecord]) -> bool {
    let is_app = |run: &Runnable| {
        matches!(
            run,
            Runnable::Open {
                target: TileTarget::App(_),
                ..
            }
        )
    };
    routine.steps.iter().any(|step| match &step.run {
        StepRun::Do(run) => is_app(run),
        StepRun::Command(id) => commands
            .iter()
            .any(|command| command.id == *id && is_app(&command.run)),
        StepRun::Wait(_) | StepRun::Hive(_) => false,
    })
}
