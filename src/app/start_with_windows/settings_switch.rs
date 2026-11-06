//! Start with Windows as Settings shows it. The entries are read and changed
//! off the UI thread, since the task is a call into the Task Scheduler: a
//! job turns the switch on or off, or only reads, and always ends with a
//! reading of both entries. The switch shows the last reading landed, asked
//! for when Settings opens, when the switch's page comes into view and after
//! each change, so a change shows once its reading lands; a read is never
//! asked while a job is on its way, whose reading answers it too.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::{PointedBy, SignInHands, SignInReadings, remove_for_install, turn_on};

/// What the switch asks of the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SwitchJob {
    Read,
    Turn(bool),
}

/// What a job came to: the reading after it, a line for the error stream,
/// and why a change failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct SwitchOutcome {
    /// Whether an entry turned on starts this program; `None` unread.
    pub(in crate::app) starts: Option<bool>,
    /// An entry turned on starts another program too.
    pub(in crate::app) other_starts: bool,
    pub(in crate::app) said: Option<String>,
    pub(in crate::app) failed: Option<String>,
}

/// Carry out `job` for `program` through `hands`, the task allowed when
/// `installed`, then read both entries. Turning it off takes only the
/// entries that start `program`: another copy's stay.
pub(in crate::app) fn serve_switch(
    hands: &mut dyn SignInHands,
    program: &Path,
    installed: bool,
    job: SwitchJob,
) -> SwitchOutcome {
    let mut outcome = SwitchOutcome::default();
    match job {
        SwitchJob::Read => {}
        SwitchJob::Turn(true) => match turn_on(hands, program, installed) {
            Ok(pointed) => outcome.said = said_of(pointed),
            Err(error) => outcome.failed = Some(error),
        },
        SwitchJob::Turn(false) => match remove_for_install(hands, &[program.to_path_buf()]) {
            Ok(removal) => outcome.failed = removal.task_unchecked,
            Err(error) => outcome.failed = Some(error),
        },
    }
    let readings = SignInReadings::read(hands, true);
    outcome.starts = match readings.starts(program) {
        false if readings.unread.is_some() => None,
        starts => Some(starts),
    };
    outcome.other_starts = readings.starts_other(program);
    outcome
}

/// The error stream's line for how the switch came to be on, when it is
/// not the plain one.
fn said_of(pointed: PointedBy) -> Option<String> {
    match pointed {
        PointedBy::Task | PointedBy::Run => None,
        PointedBy::RunInstead { refused, stale_kept: None } => {
            Some(format!("hexway: the sign-in task was refused ({refused}), so the Run value starts Hexway"))
        }
        PointedBy::RunInstead { refused, stale_kept: Some(error) } => Some(format!(
            "hexway: the sign-in task was refused ({refused}), so the Run value starts Hexway; the task from before \
             stays: {error}"
        )),
        PointedBy::RunKept(error) => Some(format!("hexway: the Run value could not go ({error}), so it alone starts Hexway")),
        PointedBy::TaskBesideRun(error) => {
            Some(format!("hexway: the sign-in task starts Hexway, and another program's Run value stays: {error}"))
        }
    }
}

/// The last reading the switch shows, and the jobs on their way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct SignInCache {
    starts: Option<bool>,
    other_starts: bool,
    waiting: usize,
    /// The switch's page was in view at the last look.
    page_shown: bool,
}

impl SignInCache {
    /// Whether a read is worth asking: none while a job is on its way.
    pub(in crate::app) fn wants_read(&self) -> bool {
        self.waiting == 0
    }

    /// A job was handed to the worker.
    pub(in crate::app) fn asked(&mut self) {
        self.waiting += 1;
    }

    /// Whether the switch's page, `shown` now, has just come into view.
    pub(in crate::app) fn page_came_into_view(&mut self, shown: bool) -> bool {
        let came = shown && !self.page_shown;
        self.page_shown = shown;
        came
    }

    /// Take a job's reading. Returns whether jobs are still on their way.
    pub(in crate::app) fn landed(&mut self, outcome: &SwitchOutcome) -> bool {
        self.waiting = self.waiting.saturating_sub(1);
        self.starts = outcome.starts;
        self.other_starts = outcome.other_starts;
        self.waiting > 0
    }

    /// What the switch shows; `None` before a reading lands, or unread.
    pub(in crate::app) fn starts(&self) -> Option<bool> {
        self.starts
    }

    pub(in crate::app) fn other_starts(&self) -> bool {
        self.other_starts
    }
}
