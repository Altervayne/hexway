//! The pure part of exporting an edited recording: the runs of the tick
//! grid it keeps, the size and bit rate it writes at and the stretches of
//! output each set of marks shows over (`export_plan`), and its sound cut
//! to the same runs (`sound_cut`).

// Submodules.
mod export_plan;
mod sound_cut;

pub(crate) use export_plan::ExportPlan;
pub(crate) use sound_cut::{PieceCut, SoundPiece, sound_pieces};
