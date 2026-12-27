//! What stands on a growing icon's tile, drawn at a size that is not its own:
//! an image filtered smoothly, down from a larger one or up from a smaller one
//! until the larger is here, and a line of text through a scale. An icon at
//! rest is drawn one pixel to one pixel instead (`image`).

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_EXTEND_MODE_CLAMP,
    D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
};
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalRect, LogicalSize};
use super::render_context::{RenderContext, draw_error};
use super::shape::Shape;
use super::text_style::TextStyle;

impl RenderContext<'_> {
    /// Draw the image under `key` over the whole of `bounds` (window DIPs), on
    /// whole device pixels, at `opacity`. Returns false, and draws nothing,
    /// when the device does not hold it.
    pub fn draw_image_stretched(&mut self, key: u64, bounds: LogicalRect, opacity: f32) -> Result<bool, Error> {
        let Some((bitmap, ..)) = self.device.images().borrow_mut().get(key) else {
            return Ok(false);
        };
        let bounds = self.scale.snap_rect(bounds);
        let destination = D2D_RECT_F {
            left: self.bar_origin.x + bounds.left,
            top: self.bar_origin.y + bounds.top,
            right: self.bar_origin.x + bounds.right,
            bottom: self.bar_origin.y + bounds.bottom,
        };
        // SAFETY: draws a bitmap of this device into the bound target.
        unsafe {
            self.context.DrawBitmap(
                &bitmap,
                Some(&destination),
                opacity,
                D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
                None,
                None,
            );
        }
        Ok(true)
    }

    /// Fill `shape` with the whole of the image under `key`, taking its
    /// outline. Returns false, and draws nothing, when the device does not
    /// hold it.
    pub fn fill_shape_with_image_stretched(&mut self, shape: &Shape, key: u64, opacity: f32) -> Result<bool, Error> {
        let Some((bitmap, width, height)) = self.device.images().borrow_mut().get(key) else {
            return Ok(false);
        };
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let bounds = placed.bounds();
        let (geometry, transform) = self.place(&placed)?;
        let bitmap_properties = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
        };
        // The bitmap is stored at 96 DPI, so a pixel of it is one DIP before
        // the brush stretches it.
        let brush_properties = D2D1_BRUSH_PROPERTIES {
            opacity,
            transform: Matrix3x2::scale(bounds.width() / width as f32, bounds.height() / height as f32),
        };
        // SAFETY: a brush over a bitmap of this device, filling the placed
        // geometry under its transform, reset to identity after.
        unsafe {
            let brush = self
                .context
                .CreateBitmapBrush(&bitmap, Some(&bitmap_properties), Some(&brush_properties))
                .map_err(draw_error)?;
            self.context.SetTransform(&transform);
            self.context.FillGeometry(&geometry, &brush, None);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(true)
    }

    /// Draw `text` with its ink centred in `bounds` (window DIPs), as
    /// `draw_text_ink_centred` does, `grown` times as large as `style` is.
    pub fn draw_text_grown(
        &mut self,
        text: &str,
        style: TextStyle,
        (bounds, grown): (LogicalRect, f32),
        color: Color,
    ) -> Result<(), Error> {
        if grown == 1.0 {
            return self.draw_text_ink_centred(text, style, bounds, color);
        }
        let brush = self.solid_brush(color)?;
        let size = LogicalSize { width: bounds.width().max(0.0) / grown, height: bounds.height().max(0.0) / grown };
        let (layout, across) = self.ink_centred_layout(text, style, size)?;
        let (line, baseline) = self.text_line(style);
        let down = (line + self.device.text_core().capital_height(style)) / 2.0 - baseline;
        let scaled = Matrix3x2 {
            M11: grown,
            M12: 0.0,
            M21: 0.0,
            M22: grown,
            M31: self.bar_origin.x + bounds.left,
            M32: self.bar_origin.y + bounds.top,
        };
        // SAFETY: draws a valid layout of this device's text core under its
        // transform, reset to identity after.
        unsafe {
            self.context.SetTransform(&scaled);
            self.context.DrawTextLayout(Vector2 { X: across, Y: down }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }
}
