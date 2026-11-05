//! Hexspan, the screen ruler, as drawn: its overlay on each screen with the
//! instrument bar (`span_overlay`), its lines, box and guides
//! (`measure_line`), its Spacing arms (`spacing`), and what its labels read
//! (`span_readout`).

// Submodules.
mod measure_line;
mod spacing;
mod span_overlay;
mod span_readout;

pub use span_overlay::{SpanControl, SpanPainter, SpanScreen, span_control, span_shortcut};
