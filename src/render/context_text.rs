//! The text calls of the drawing handle: measuring, caret stops, line
//! metrics, and drawing a line of text within its bounds, all through the
//! device's shared text core.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalRect, LogicalSize};
use super::render_context::RenderContext;
use super::text_style::{TextAlignment, TextStyle};

impl RenderContext<'_> {
    /// Measure `text` in `style`, in DIPs. A failure measures as nothing.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> LogicalSize {
        self.device
            .text_core()
            .measure_context()
            .measure_text(text, style)
    }

    /// The x of each caret stop of `text` in `style`, from before its first
    /// character to after its last, measured from its start. A failure
    /// measures every stop at the start.
    pub fn caret_stops(&self, text: &str, style: TextStyle) -> Vec<f32> {
        self.device
            .text_core()
            .measure_context()
            .caret_stops(text, style)
    }

    /// The line height of text in `style`, and its baseline from the line's
    /// top: where `draw_text`'s line sits, centred on its bounds' height.
    pub fn text_line(&self, style: TextStyle) -> (f32, f32) {
        self.device.text_core().line_metrics(style)
    }

    /// Draw `text` in `style`, aligned within `bounds` (bar-local DIPs) and
    /// centred on its height, filled with `color`. Text too long for the bounds
    /// ends in an ellipsis.
    pub fn draw_text(
        &mut self,
        text: &str,
        style: TextStyle,
        bounds: LogicalRect,
        color: Color,
        alignment: TextAlignment,
    ) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let bounds_size = LogicalSize {
            width: bounds.width().max(0.0),
            height: bounds.height().max(0.0),
        };
        let layout =
            self.device
                .text_core()
                .create_draw_layout(text, style, bounds_size, alignment)?;
        let origin = Vector2 {
            X: self.bar_origin.x + bounds.left,
            Y: self.bar_origin.y + bounds.top,
        };
        // SAFETY: draws the configured layout within the clipped target. Origins
        // stay snapped (no `NO_SNAP`), so glyphs sit on the pixel grid.
        unsafe {
            self.context
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }
}
