//! The memory-load readout: a text label that shows the latest system
//! memory-load sample and draws it within the bounds the zone layout assigns.
//! Like the clock it is a pure `&self` drawer, but its value is pushed in from a
//! background worker rather than pulled fresh at draw time, so it reads a shared
//! cell the bar keeps current instead of calling the OS itself.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetState};

// #####################
// # Shared load cell #
// #####################

/// The latest system memory-load percentage, shared between the bar (which
/// writes each new sample) and the readout (which reads it at draw time). An
/// `Rc<Cell>`, not `Arc`/`Mutex`, on purpose: the value only ever crosses the UI
/// thread — the background worker sends the raw `u8` through the posted wakeup
/// message and never touches this cell — so a `!Send` cell both suffices and
/// structurally confines the cell to the UI thread. `None` until the first
/// sample lands, which the readout shows as a neutral placeholder.
pub type SharedMemoryLoad = Rc<Cell<Option<u8>>>;

// ===================
//  Label color — the warm off-white the clock and launcher use, so the three
//  bar labels read as one family. Brand orange stays an interactive accent.
// ===================
const MEMORY_TEXT_COLOR: Color = Color {
    red: 0.909_803_9,
    green: 0.901_960_8,
    blue: 0.886_274_5,
    alpha: 1.0,
};

/// Horizontal breathing room around the label, in DIPs. Matches the clock and
/// launcher so the bar labels share one rhythm.
const MEMORY_HORIZONTAL_PADDING: f32 = 6.0;

/// A text label showing the system memory load, reading the shared cell the bar
/// keeps current.
pub struct MemoryReadout {
    memory_load: SharedMemoryLoad,
}

impl MemoryReadout {
    pub fn new(memory_load: SharedMemoryLoad) -> MemoryReadout {
        MemoryReadout { memory_load }
    }

    /// The label text for the current sample: the percentage once one has
    /// landed, a neutral placeholder before then.
    fn current_text(&self) -> String {
        match self.memory_load.get() {
            Some(percent) => format!("RAM {percent}%"),
            None => "RAM --".to_owned(),
        }
    }
}

impl Widget for MemoryReadout {
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize {
        let text_size = context.measure_text(&self.current_text(), TextStyle::BarPrimary);
        LogicalSize {
            width: text_size.width + MEMORY_HORIZONTAL_PADDING * 2.0,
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
            MEMORY_TEXT_COLOR,
            TextAlignment::Center,
        )
    }
}
