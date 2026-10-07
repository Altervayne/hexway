//! The brushes a shape fills with: a solid colour, or a two-stop gradient in
//! the shape's own space, top to bottom or left to right.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D1_GRADIENT_STOP;
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, ID2D1Brush,
    ID2D1RenderTarget,
};
use windows::core::Interface;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::geometry::LogicalSize;
use super::render_context::{RenderContext, draw_error, to_direct2d_color};
use super::shape::Fill;

impl RenderContext<'_> {
    /// The brush for a fill, in the shape's own space: a gradient runs from
    /// its top or left (zero) to its bottom or right edge.
    pub(super) fn fill_brush(&self, fill: Fill, size: LogicalSize) -> Result<ID2D1Brush, Error> {
        let (top, bottom, end) = match fill {
            Fill::Solid(color) => return self.solid_brush(color),
            Fill::VerticalGradient { top, bottom } => (
                top,
                bottom,
                Vector2 {
                    X: 0.0,
                    Y: size.height,
                },
            ),
            Fill::HorizontalGradient { left, right } => (
                left,
                right,
                Vector2 {
                    X: size.width,
                    Y: 0.0,
                },
            ),
        };
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_direct2d_color(top),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_direct2d_color(bottom),
            },
        ];
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: 0.0, Y: 0.0 },
            endPoint: end,
        };
        // SAFETY: a two-stop collection and a brush over it, both on the bound
        // device context.
        unsafe {
            let render_target: &ID2D1RenderTarget = self.context;
            let collection = render_target
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .map_err(draw_error)?;
            let brush = self
                .context
                .CreateLinearGradientBrush(&properties, None, &collection)
                .map_err(draw_error)?;
            brush.cast().map_err(draw_error)
        }
    }
}
