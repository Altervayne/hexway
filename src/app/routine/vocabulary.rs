//! The runner's vocabulary: a run's plan (each step's work, how it fails,
//! how long it may take, the window it waits for and where that goes), the
//! ticket each launch carries, what comes back from a launch, a window
//! search, a placement and the chip, and what the runner asks the
//! application to do.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::app::windows::matcher::StepMatcher;
use crate::config::{IfOpen, OnFailure, WindowPlace};
use crate::platform::{ForeignWindow, LaunchRequest};
use crate::ui::QuickAction;
use crate::ui::copy::Phrase;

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
    /// Bring the hive with this id forward in its own mode, never running
    /// its rebuild.
    Hive(String),
    Wait(Duration),
    /// A step this build cannot run, and why.
    Unavailable(Phrase),
    /// An action whose module is not added, and the words that name it: the
    /// run says them whatever the step does on a failure.
    NotAdded(Phrase),
}

/// The window a step waits for, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct WindowWork {
    pub(in crate::app) if_open: IfOpen,
    pub(in crate::app) matcher: StepMatcher,
    pub(in crate::app) place: Option<WindowPlace>,
}

impl WindowWork {
    /// Whether the step looks at what is open before it launches: it may use
    /// or skip an open window, and something names its window.
    pub(in crate::app) fn asks_what_is_open(&self) -> bool {
        self.if_open != IfOpen::Another && !self.matcher.is_empty()
    }

    /// Whether the step uses its app's window already open, when there is one.
    pub(in crate::app) fn uses_open_window(&self) -> bool {
        self.if_open == IfOpen::Use && self.asks_what_is_open()
    }
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PlannedStep {
    /// What the chip calls it: "cargo", "Lock", "Waiting 3 s".
    pub(in crate::app) label: Phrase,
    pub(in crate::app) work: StepWork,
    pub(in crate::app) on_failure: OnFailure,
    pub(in crate::app) timeout: Duration,
    /// The window it waits for, when it waits for one.
    pub(in crate::app) window: Option<WindowWork>,
}

/// A routine ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct RunPlan {
    /// The routine, by id.
    pub(in crate::app) routine: String,
    pub(in crate::app) name: Phrase,
    pub(in crate::app) steps: Vec<PlannedStep>,
    /// The step whose window comes forward at the end; `None` for the last
    /// step that found one.
    pub(in crate::app) finish_on: Option<usize>,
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
    Failed(Phrase),
}

/// A window a step found: its token and the generation the model gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct FoundWindow {
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) generation: u32,
}

/// What became of a placement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum PlaceReport {
    Placed,
    /// Placed on the main screen, since the screen it named, by this name,
    /// is not connected.
    OnMainScreen(Phrase),
    /// Left where the app put it, and why, as the end line says it.
    NotPlaced(Phrase),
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
        label: Phrase,
        request: LaunchRequest,
        watch_exit: bool,
        timeout: Duration,
    },
    /// Run a Hexway action, then report it done.
    Action { ticket: Ticket, action: QuickAction },
    /// Bring a hive forward, then report it done.
    Hive { ticket: Ticket, hive: String },
    /// Start looking for the step's window among windows that appear from
    /// now on, and report the first that matches.
    WatchWindows {
        ticket: Ticket,
        matcher: StepMatcher,
    },
    /// Say whether a window of the step's app is open now.
    FindOpen {
        ticket: Ticket,
        matcher: StepMatcher,
    },
    /// Put the step's window in its place, then report how it went.
    Place {
        ticket: Ticket,
        label: Phrase,
        window: FoundWindow,
        place: WindowPlace,
    },
    /// The run ended: bring this window forward, if nothing outside the run
    /// came forward meanwhile.
    FinishOn(FoundWindow),
}
