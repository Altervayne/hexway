//! Telemetry: CPU and memory load, plus the network rates down and up on a
//! horizontal console bar, each in a slot of fixed width, so a changing value never moves
//! a neighbour. Samples arrive from the metrics worker through the bar, which
//! repaints only when a shown value changes. Past the threshold a value and
//! its meter turn to the accent.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use super::rate_format::format_rate_compact;
use super::telemetry_slot::{self, Reading};
use super::telemetry_vertical;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::bar::{BarSpec, Density, Orientation, WidgetFrame};
use crate::ui::widget::Widget;

/// The load past which a value turns to the accent: strictly above 85, so 85
/// itself stays neutral.
pub(super) const THRESHOLD_PERCENT: u8 = 85;

/// The gap between two slots.
pub(in crate::ui) const SLOT_GAP: f32 = 12.0;
/// The premium CPU and RAM slots, and the premium value's width at a slot's
/// end.
pub(in crate::ui) const PREMIUM_SLOT_WIDTH: f32 = 64.0;
pub(in crate::ui) const PREMIUM_VALUE_WIDTH: f32 = 36.0;
/// The console CPU, RAM and NET slots: stacked on a comfortable bar, on one
/// row otherwise. Each fits the widest text it can show, "100%" beside "RAM"
/// and "dn 100M", with room to spare.
pub(in crate::ui) const STACKED_SLOT_WIDTHS: [f32; 3] = [40.0, 40.0, 56.0];
pub(in crate::ui) const ROW_SLOT_WIDTHS: [f32; 3] = [67.0, 67.0, 46.0];
/// A slim cell's length down the bar and the gap between the two; a Wide
/// row's height.
const SLIM_CELL: f32 = 36.0;
const SLIM_CELL_GAP: f32 = 4.0;
const WIDE_ROW: f32 = 28.0;
/// The room telemetry keeps around its content inside its element: at each
/// end along the bar, and at each side across a Wide row.
const CONTENT_INSET: f32 = 8.0;

// ###################
// # Telemetry cells #
// ###################

/// The latest samples, shared between the bar (which writes them) and the
/// telemetry widget (which reads them at draw time). `Rc<Cell>` on purpose:
/// the worker sends scalars through the posted wakeup and never touches these,
/// so they are confined to the UI thread. `None` until the first sample.
#[derive(Clone)]
pub(in crate::ui) struct TelemetryCells {
    cpu: Rc<Cell<Option<u8>>>,
    memory: Rc<Cell<Option<u8>>>,
    received: Rc<Cell<Option<u64>>>,
    sent: Rc<Cell<Option<u64>>>,
}

impl TelemetryCells {
    pub(in crate::ui) fn new() -> TelemetryCells {
        TelemetryCells {
            cpu: Rc::new(Cell::new(None)),
            memory: Rc::new(Cell::new(None)),
            received: Rc::new(Cell::new(None)),
            sent: Rc::new(Cell::new(None)),
        }
    }

    /// Store a CPU load; reports whether the shown percentage changed.
    pub(in crate::ui) fn set_cpu(&self, percent: u8) -> bool {
        self.cpu.replace(Some(percent)) != Some(percent)
    }

    /// Store a memory load; reports whether the shown percentage changed.
    pub(in crate::ui) fn set_memory(&self, percent: u8) -> bool {
        self.memory.replace(Some(percent)) != Some(percent)
    }

    /// The network's rates last stored, received then sent.
    pub(in crate::ui) fn rates(&self) -> Option<(u64, u64)> {
        self.received.get().zip(self.sent.get())
    }

    /// Store the received and sent rates; reports whether a shown label
    /// changed, which it never does on a bar that does not show the rates.
    pub(in crate::ui) fn set_network(&self, received: u64, sent: u64, shown: bool) -> bool {
        let changed = |cell: &Cell<Option<u64>>, rate: u64| {
            cell.replace(Some(rate)).map(format_rate_compact) != Some(format_rate_compact(rate))
        };
        let received_changed = changed(&self.received, received);
        let sent_changed = changed(&self.sent, sent);
        shown && (received_changed || sent_changed)
    }
}

// #############
// # Telemetry #
// #############

pub(in crate::ui) struct Telemetry {
    cells: TelemetryCells,
}

impl Telemetry {
    pub(in crate::ui) fn new(cells: TelemetryCells) -> Telemetry {
        Telemetry { cells }
    }
}

/// The length of slots of `widths`, `SLOT_GAP` apart.
fn run(widths: &[f32]) -> f32 {
    widths.iter().sum::<f32>() + SLOT_GAP * (widths.len() as f32 - 1.0)
}

/// The slots along a horizontal bar: premium CPU and RAM, console CPU, RAM
/// and NET, stacked on a comfortable bar and on one row otherwise.
fn slot_widths(spec: &BarSpec) -> &'static [f32] {
    if !spec.is_console() {
        &[PREMIUM_SLOT_WIDTH; 2]
    } else if spec.density() == Density::Comfortable {
        &STACKED_SLOT_WIDTHS
    } else {
        &ROW_SLOT_WIDTHS
    }
}

/// The length along the bar of telemetry's slots, or of its two cells or
/// rows down a vertical bar.
fn content_main(spec: &BarSpec) -> f32 {
    match spec.orientation() {
        Orientation::Vertical if spec.is_wide() => WIDE_ROW * 2.0,
        Orientation::Vertical => SLIM_CELL * 2.0 + SLIM_CELL_GAP,
        Orientation::Horizontal => run(slot_widths(spec)),
    }
}

/// Telemetry's extent along the bar: its content with `CONTENT_INSET` at
/// each end. A Wide bar's rows fill theirs and keep the inset across.
pub(in crate::ui) fn telemetry_main(spec: &BarSpec) -> f32 {
    if spec.is_wide() {
        return content_main(spec);
    }
    content_main(spec) + CONTENT_INSET * 2.0
}

/// The box telemetry's slots, cells or rows fill in an element of `bounds`:
/// centred along the bar, and `CONTENT_INSET` in from each side across a Wide
/// row.
pub(in crate::ui) fn telemetry_content(spec: &BarSpec, bounds: LogicalRect) -> LogicalRect {
    let length = content_main(spec);
    match spec.orientation() {
        Orientation::Horizontal => {
            let left = bounds.left + (bounds.width() - length) / 2.0;
            LogicalRect {
                left,
                right: left + length,
                ..bounds
            }
        }
        Orientation::Vertical => {
            let top = bounds.top + (bounds.height() - length) / 2.0;
            let inset = if spec.is_wide() { CONTENT_INSET } else { 0.0 };
            LogicalRect {
                left: bounds.left + inset,
                top,
                right: bounds.right - inset,
                bottom: top + length,
            }
        }
    }
}

/// The slots along a horizontal bar in an element of `bounds`, `SLOT_GAP`
/// apart from the content's start: CPU, RAM, then NET on console.
pub(in crate::ui) fn telemetry_slot_rects(spec: &BarSpec, bounds: LogicalRect) -> Vec<LogicalRect> {
    let content = telemetry_content(spec, bounds);
    let mut left = content.left;
    slot_widths(spec)
        .iter()
        .map(|width| {
            let slot = LogicalRect {
                left,
                right: left + width,
                ..content
            };
            left += width + SLOT_GAP;
            slot
        })
        .collect()
}

/// The two cells (slim) or rows (Wide) down a vertical bar in an element of
/// `bounds`: CPU, then RAM.
pub(in crate::ui) fn telemetry_cells(spec: &BarSpec, bounds: LogicalRect) -> [LogicalRect; 2] {
    let content = telemetry_content(spec, bounds);
    let (cell_height, gap) = if spec.is_wide() {
        (WIDE_ROW, 0.0)
    } else {
        (SLIM_CELL, SLIM_CELL_GAP)
    };
    [0.0, 1.0].map(|place| {
        let top = content.top + place * (cell_height + gap);
        LogicalRect {
            top,
            bottom: top + cell_height,
            ..content
        }
    })
}

impl Widget for Telemetry {
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let readings = [
            Reading::percent(telemetry_slot::CPU_LABEL, self.cells.cpu.get()),
            Reading::percent(telemetry_slot::MEMORY_LABEL, self.cells.memory.get()),
        ];

        if spec.orientation() == Orientation::Vertical {
            for (cell, reading) in telemetry_cells(spec, frame.bounds).into_iter().zip(readings) {
                if spec.is_wide() {
                    telemetry_vertical::draw_wide_row(context, cell, reading, frame.look)?;
                } else {
                    telemetry_vertical::draw_slim_cell(context, cell, reading, frame.look)?;
                }
            }
            return Ok(());
        }

        let slots = telemetry_slot_rects(spec, frame.bounds);
        if !spec.is_console() {
            telemetry_slot::draw_premium_slot(context, slots[0], readings[0], frame.look)?;
            return telemetry_slot::draw_premium_slot(context, slots[1], readings[1], frame.look);
        }

        // Console stacks label, value, and segments on a comfortable bar, and
        // puts label and value on one row on a tighter one.
        let stacked = spec.density() == Density::Comfortable;
        telemetry_slot::draw_console_slot(context, slots[0], readings[0], stacked, frame.look)?;
        telemetry_slot::draw_console_slot(context, slots[1], readings[1], stacked, frame.look)?;
        let rates = [self.cells.received.get(), self.cells.sent.get()].map(|rate| {
            rate.map(format_rate_compact)
                .unwrap_or_else(|| "--".to_owned())
        });
        telemetry_slot::draw_network_slot(context, slots[2], &rates, stacked, frame.look)
    }
}
