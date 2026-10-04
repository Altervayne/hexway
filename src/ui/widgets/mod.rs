//! The widget set: the clock, the hub-toggle button, and the metric readout.

// Submodules.
mod clock;
mod hub_toggle;
mod metric;

// Re-exported for the bar to assemble.
pub(super) use clock::Clock;
pub(super) use hub_toggle::HubToggleButton;
pub(super) use metric::{MetricReadout, MetricSample, SharedMetric};
