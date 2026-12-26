//! What a window's glass needs of Windows: whether effects may show and how
//! fast they are, followed on a thread of its own, and a beat for each frame
//! the desktop composes, which its motions are stepped by. Neither runs until
//! glass is asked for.

// Submodules.
mod ask_queue;
mod effects_source;
mod effects_watch;
mod frame_beat;
mod thread_queue;

pub use effects_watch::{EffectsReading, EffectsRefused, EffectsWatch};
pub use frame_beat::FrameBeat;
pub use thread_queue::ThreadQueue;
