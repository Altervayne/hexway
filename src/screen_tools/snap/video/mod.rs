//! The pure part of exporting an edited recording: the runs of the tick
//! grid it keeps, the size and bit rate it writes at and the stretches of
//! output each set of marks shows over (`export_plan`), and its sound cut
//! to the same runs (`sound_cut`). The room it needs is `export_space`.

// Submodules.
mod export_plan;
mod export_space;
mod sound_cut;

pub(crate) use export_plan::{ExportPlan, source_rate};
pub(crate) use export_space::{export_estimate, export_has_room};
pub(crate) use sound_cut::{PieceCut, SoundPiece, sound_pieces};
