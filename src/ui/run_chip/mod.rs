//! The run chip: where a running routine shows itself, beside the Start
//! button, in a window that takes clicks and never focus. It is status, never
//! a launcher: the routine's name, the step running, a station per step, how
//! far it is, and Stop. A failure turns it into the pause notice (Retry, Skip,
//! Stop, and the count down to the stop); the end of a run leaves one line
//! saying how it ended. The application builds what it shows from the runner
//! (`RunChipView`) and draws it here; a click comes back as a `RunChipAction`.

// Submodules.
mod buttons;
mod chip;
mod draw;
mod marks;

pub use chip::RunChip;
pub(in crate::ui) use marks::{draw_critical_pip, draw_stations};

// ##########
// # States #
// ##########

/// One station of the strip: a step, by how far it got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationState {
    Pending,
    Running,
    Done,
    Failed,
}

/// What the chip says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunChipMode {
    /// A step is under way: what it is doing.
    Running { line: String },
    /// A step failed and the run waits: why, and the seconds until it stops.
    Paused { notice: String, seconds_left: u32 },
    /// The run ended: how. A line about a change Hexway made may offer to
    /// undo it.
    Ended {
        line: String,
        failed: bool,
        undo: bool,
    },
}

/// Everything the chip shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunChipView {
    pub name: String,
    pub stations: Vec<StationState>,
    /// The step shown, counted from 1.
    pub step: usize,
    pub mode: RunChipMode,
    /// A second start was refused while this run goes on.
    pub pulsing: bool,
}

/// What a click on the chip asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunChipAction {
    Stop,
    Retry,
    Skip,
    Close,
    /// Undo what the line says was done.
    Undo,
}

/// A routine's run as its tile in Start shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineProgress {
    /// The routine, by id.
    pub routine: String,
    pub stations: Vec<StationState>,
    /// It stopped on a failure: the tile wears the critical pip until it runs
    /// again.
    pub failed: bool,
}
