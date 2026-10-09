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

// -- Crate Imports --
use crate::locale::Catalog;
use crate::ui::copy::Phrase;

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

/// What the chip says: phrases from the application, text once worded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunChipMode<Text = Phrase> {
    /// A step is under way: what it is doing.
    Running { line: Text },
    /// A step failed and the run waits: why, and the seconds until it stops.
    Paused { notice: Text, seconds_left: u32 },
    /// The run ended: how. A line about a change Hexway made may offer to
    /// undo it.
    Ended { line: Text, failed: bool, undo: bool },
}

/// What the chip says once worded.
pub(super) type WordedMode = RunChipMode<String>;

/// Everything the chip shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunChipView<Text = Phrase> {
    pub name: Text,
    pub stations: Vec<StationState>,
    /// The step shown, counted from 1.
    pub step: usize,
    pub mode: RunChipMode<Text>,
    /// A second start was refused while this run goes on.
    pub pulsing: bool,
}

impl RunChipView {
    /// The view in `catalog`'s language.
    fn worded(&self, catalog: &Catalog) -> RunChipView<String> {
        let mode: WordedMode = match &self.mode {
            RunChipMode::Running { line } => WordedMode::Running {
                line: line.render(catalog),
            },
            RunChipMode::Paused {
                notice,
                seconds_left,
            } => WordedMode::Paused {
                notice: notice.render(catalog),
                seconds_left: *seconds_left,
            },
            RunChipMode::Ended { line, failed, undo } => WordedMode::Ended {
                line: line.render(catalog),
                failed: *failed,
                undo: *undo,
            },
        };
        RunChipView {
            name: self.name.render(catalog),
            stations: self.stations.clone(),
            step: self.step,
            mode,
            pulsing: self.pulsing,
        }
    }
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
