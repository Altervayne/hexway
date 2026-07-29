//! The metric readout: a text label that shows the latest sample of one system
//! metric and draws it within the bounds the zone layout assigns. Like the clock
//! it is a pure `&self` drawer, but its value is pushed in from a background
//! worker rather than pulled fresh at draw time, so it reads a shared cell the
//! bar keeps current instead of calling the OS itself. One readout type serves
//! CPU, memory, and network: the sample it holds decides how it formats, so it
//! needs no per-metric knowledge beyond its label.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetState};

// #################
// # Metric sample #
// #################

/// The pushed value a readout shows. CPU and memory are percentages; network is
/// a byte rate — two shapes, one type, so a single readout formats any metric.
/// Stays inside `ui`: the worker posts a raw scalar and `app` routes it, so this
/// enum never has to cross the boundary into `app`.
#[derive(Clone, Copy)]
pub enum MetricSample {
    /// A load percentage in `0..=100`, rendered as `"{value}%"`.
    Percent(u8),
    /// A throughput in bytes per second, rendered through `format_rate`.
    Rate(u64),
}

/// The latest sample of one metric, shared between the bar (which writes each new
/// sample) and the readout (which reads it at draw time). An `Rc<Cell>`, not
/// `Arc`/`Mutex`, on purpose: the value only ever crosses the UI thread — the
/// background worker sends the raw scalar through the posted wakeup message and
/// never touches this cell — so a `!Send` cell both suffices and structurally
/// confines the cell to the UI thread. `None` until the first sample lands, which
/// the readout shows as a neutral placeholder.
pub type SharedMetric = Rc<Cell<Option<MetricSample>>>;

// ===================
//  Label color — the warm off-white the clock and launcher use, so the bar
//  labels read as one family. Brand orange stays an interactive accent.
// ===================
const METRIC_TEXT_COLOR: Color = Color {
    red: 0.909_803_9,
    green: 0.901_960_8,
    blue: 0.886_274_5,
    alpha: 1.0,
};

/// Horizontal breathing room around the label, in DIPs. Matches the clock and
/// launcher so the bar labels share one rhythm.
const METRIC_HORIZONTAL_PADDING: f32 = 6.0;

// #################
// # Metric readout #
// #################

/// A text label showing one metric, reading the shared cell the bar keeps
/// current. `label` is the fixed prefix (`"CPU"` / `"RAM"` / `"NET"`); the sample
/// variant, not the label, decides how the value is formatted.
pub struct MetricReadout {
    label: &'static str,
    sample: SharedMetric,
}

impl MetricReadout {
    pub fn new(label: &'static str, sample: SharedMetric) -> MetricReadout {
        MetricReadout { label, sample }
    }

    /// The label text for the current sample: the formatted value once one has
    /// landed, a neutral placeholder before then.
    fn current_text(&self) -> String {
        match self.sample.get() {
            Some(MetricSample::Percent(percent)) => format!("{} {percent}%", self.label),
            Some(MetricSample::Rate(bytes_per_second)) => {
                format!("{} {}", self.label, format_rate(bytes_per_second))
            }
            None => format!("{} --", self.label),
        }
    }
}

impl Widget for MetricReadout {
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize {
        let text_size = context.measure_text(&self.current_text(), TextStyle::BarPrimary);
        LogicalSize {
            width: text_size.width + METRIC_HORIZONTAL_PADDING * 2.0,
            // Fill the bar's thickness so the label centers within it.
            height: available_thickness,
        }
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        bounds: LogicalRect,
        _state: WidgetState,
    ) -> Result<(), RenderError> {
        // A readout has no interactive appearance, so it ignores `state`.
        context.draw_text(
            &self.current_text(),
            TextStyle::BarPrimary,
            bounds,
            METRIC_TEXT_COLOR,
            TextAlignment::Center,
        )
    }
}

// ###############
// # Rate format #
// ###############

/// Render a byte-per-second throughput as a compact label, stepping up through
/// the byte units so a busy link reads `"1.2 MB/s"` rather than a wall of digits.
fn format_rate(bytes_per_second: u64) -> String {
    // Bytes step by 1024 through the units, matching how byte quantities scale
    // elsewhere; one decimal keeps the readout compact but still legible.
    const UNIT_STEP: f64 = 1024.0;
    const UNIT_LABELS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];

    let mut scaled_value = bytes_per_second as f64;
    let mut unit_index = 0;
    while scaled_value >= UNIT_STEP && unit_index < UNIT_LABELS.len() - 1 {
        scaled_value /= UNIT_STEP;
        unit_index += 1;
    }
    format!("{scaled_value:.1} {}", UNIT_LABELS[unit_index])
}
