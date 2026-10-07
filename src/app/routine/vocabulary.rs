//! The runner's vocabulary: a run's plan (each step's work, how it fails,
//! how long it may take), the ticket each launch carries, what comes back
//! from a launch and from the chip, and what the runner asks the application
//! to do.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::OnFailure;
use crate::platform::LaunchRequest;
use crate::ui::QuickAction;

// ########
// # Plan #
// ########

/// What one step does, resolved before the run starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum StepWork {
    /// A launch; a hidden run's exit code is watched.
    Launch {
        request: LaunchRequest,
        watch_exit: bool,
    },
    Action(QuickAction),
    Wait(Duration),
    /// A step this build cannot run, and why.
    Unavailable(String),
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PlannedStep {
    /// What the chip calls it: "cargo", "Lock", "Waiting 3 s".
    pub(in crate::app) label: String,
    pub(in crate::app) work: StepWork,
    pub(in crate::app) on_failure: OnFailure,
    pub(in crate::app) timeout: Duration,
    /// It asks for a window placement this build does not make.
    pub(in crate::app) places_window: bool,
}

/// A routine ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct RunPlan {
    /// The routine, by id.
    pub(in crate::app) routine: String,
    pub(in crate::app) name: String,
    pub(in crate::app) steps: Vec<PlannedStep>,
}

// ##########
// # Inputs #
// ##########

/// Which run and which attempt of a step a launch belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Ticket {
    pub(in crate::app) run: u64,
    pub(in crate::app) attempt: u64,
}

/// What became of a launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum LaunchReport {
    Started,
    /// A hidden run started; its exit code follows.
    Watching,
    /// The administrator prompt was declined.
    Declined,
    Failed(String),
}

/// An answer from the chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Answer {
    Retry,
    Skip,
    Stop,
}

/// What the runner asks the application to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Effect {
    Launch {
        ticket: Ticket,
        /// What the step is called, for a report of its failure.
        label: String,
        request: LaunchRequest,
        watch_exit: bool,
        timeout: Duration,
    },
    /// Run a Hexway action, then report it done.
    Action { ticket: Ticket, action: QuickAction },
}
