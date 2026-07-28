//! The widget contract every bar element implements: report a desired size, and
//! draw within the bounds the layout assigns. Measure and draw only — input and
//! hit-testing arrive in M2 and will extend this trait.

// -- Crate Imports --
use crate::render::{Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext};

pub trait Widget {
    /// The widget's desired size in DIPs. `available_thickness` is the bar's
    /// cross-axis extent, so a widget can fill or adapt to it; `context` offers
    /// text measurement for content-sized widgets.
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize;

    /// Draw within `bounds` (bar-local DIPs), assigned by the zone layout.
    fn draw(&self, context: &mut RenderContext<'_>, bounds: LogicalRect) -> Result<(), RenderError>;
}
