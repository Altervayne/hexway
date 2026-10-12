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
use crate::ui::bar::{Density, Orientation, WidgetFrame};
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

/// `count` slots of the given widths, `SLOT_GAP` apart, centred in `bounds`
/// along x.
fn slots<const COUNT: usize>(bounds: LogicalRect, widths: [f32; COUNT]) -> [LogicalRect; COUNT] {
    let total = widths.iter().sum::<f32>() + SLOT_GAP * (COUNT as f32 - 1.0);
    let mut left = bounds.left + (bounds.width() - total) / 2.0;
    widths.map(|width| {
        let slot = LogicalRect {
            left,
            right: left + width,
            ..bounds
        };
        left += width + SLOT_GAP;
        slot
    })
}

impl Widget for Telemetry {
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let bounds = frame.bounds;
        let readings = [
            Reading::percent(telemetry_slot::CPU_LABEL, self.cells.cpu.get()),
            Reading::percent(telemetry_slot::MEMORY_LABEL, self.cells.memory.get()),
        ];

        if spec.orientation() == Orientation::Vertical {
            // Two cells (slim) or two rows (Wide), stacked and centred.
            let (cell_height, gap) = if spec.is_wide() {
                (28.0, 0.0)
            } else {
                (36.0, 4.0)
            };
            let mut top = bounds.top + (bounds.height() - cell_height * 2.0 - gap) / 2.0;
            for reading in readings {
                let cell = LogicalRect {
                    top,
                    bottom: top + cell_height,
                    ..bounds
                };
                if spec.is_wide() {
                    telemetry_vertical::draw_wide_row(context, cell, reading, frame.look)?;
                } else {
                    telemetry_vertical::draw_slim_cell(context, cell, reading, frame.look)?;
                }
                top += cell_height + gap;
            }
            return Ok(());
        }

        if !spec.is_console() {
            let [cpu, memory] = slots(bounds, [PREMIUM_SLOT_WIDTH; 2]);
            telemetry_slot::draw_premium_slot(context, cpu, readings[0], frame.look)?;
            return telemetry_slot::draw_premium_slot(context, memory, readings[1], frame.look);
        }

        // Console stacks label, value, and segments on a comfortable bar, and
        // puts label and value on one row on a tighter one.
        let stacked = spec.density() == Density::Comfortable;
        let widths = if stacked {
            STACKED_SLOT_WIDTHS
        } else {
            ROW_SLOT_WIDTHS
        };
        let [cpu, memory, network] = slots(bounds, widths);
        telemetry_slot::draw_console_slot(context, cpu, readings[0], stacked, frame.look)?;
        telemetry_slot::draw_console_slot(context, memory, readings[1], stacked, frame.look)?;
        let rates = [self.cells.received.get(), self.cells.sent.get()].map(|rate| {
            rate.map(format_rate_compact)
                .unwrap_or_else(|| "--".to_owned())
        });
        telemetry_slot::draw_network_slot(context, network, &rates, stacked, frame.look)
    }
}
