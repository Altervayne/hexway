//! The widget set: the clock, the launcher button, and the metric readout.

// Submodules.
mod clock;
mod launcher;
mod metric;

// Re-exported for the bar to assemble.
pub(super) use clock::Clock;
pub(super) use launcher::LauncherButton;
pub(super) use metric::{MetricReadout, MetricSample, SharedMetric};
