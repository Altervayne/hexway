//! The drawing handle a frame lends to `ui`: text, snapped fills, shapes,
//! outlines, strokes, clips and shadows in bar-local logical DIPs, with no
//! windows-rs type in sight. Every call translates by the bar's atlas offset;
//! the input path never does (see `WindowSurface::to_bar_local`).

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, ID2D1Bitmap1,
    ID2D1Brush, ID2D1DeviceContext, ID2D1Geometry, ID2D1RenderTarget, ID2D1StrokeStyle1,
};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::device::{RenderDevice, hresult_code};
use super::geometry::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
use super::shape::{Fill, Shape};
use super::text_style::{TextAlignment, TextStyle};

/// The Direct2D color a `Color` draws as, channel for channel.
pub(super) const fn to_direct2d_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: color.alpha,
    }
}

pub(super) fn draw_error(error: windows::core::Error) -> Error {
    Error::DrawFailed(hresult_code(&error))
}

// ##################
// # Render context #
// ##################

/// The drawing handle a widget receives inside a frame. `bar_origin` is this
/// bar's atlas offset in DIPs; `bar_size` is its logical size. Coordinates
/// passed in are bar-local (origin `0,0` at the bar's start). The atlas offset
/// is whole device pixels, so snapping bar-local coordinates is snapping
/// atlas coordinates.
pub struct RenderContext<'frame> {
    pub(super) context: &'frame ID2D1DeviceContext,
    pub(super) device: &'frame RenderDevice,
    /// The frame's bitmap, which a shadow pass leaves and returns to.
    pub(super) target: &'frame ID2D1Bitmap1,
    pub(super) bar_origin: LogicalPoint,
    pub(super) bar_size: LogicalSize,
    pub(super) scale: DpiScale,
    /// The clip the frame pushed around the bar's region of the texture.
    pub(super) frame_clip: D2D_RECT_F,
    /// How many `with_clip` scopes are open.
    pub(super) clip_depth: usize,
}

impl RenderContext<'_> {
    /// The bar's logical drawable size (DIPs). Layout positions widgets within it.
    pub fn bar_size(&self) -> LogicalSize {
        self.bar_size
    }

    /// The frame's scale, for primitives that snap to its device pixels.
    pub fn dpi_scale(&self) -> DpiScale {
        self.scale
    }

    /// Measure `text` in `style`, in DIPs. A failure measures as nothing.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> LogicalSize {
        self.device
            .text_core()
            .measure_context()
            .measure_text(text, style)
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

    /// Fill `bounds` (bar-local DIPs) with a solid `color`, snapped to device
    /// pixels and drawn aliased, so a hairline one device pixel thick covers
    /// exactly one pixel row at any scale.
    pub fn fill_rect(&mut self, bounds: LogicalRect, color: Color) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let snapped = self.scale.snap_rect(bounds);
        let rectangle = D2D_RECT_F {
            left: self.bar_origin.x + snapped.left,
            top: self.bar_origin.y + snapped.top,
            right: self.bar_origin.x + snapped.right,
            bottom: self.bar_origin.y + snapped.bottom,
        };
        // SAFETY: an aliased fill, with per-primitive antialiasing restored at
        // once so it never leaks into the next primitive.
        unsafe {
            self.context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.context.FillRectangle(&rectangle, &brush);
            self.context
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        Ok(())
    }

    /// Fill a shape, its box snapped to device pixels.
    pub fn fill_shape(&mut self, shape: &Shape, fill: Fill) -> Result<(), Error> {
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let (geometry, transform) = self.place(&placed)?;
        let brush = self.fill_brush(fill, placed.bounds().height())?;
        // SAFETY: fills under the placing transform, reset to identity after.
        unsafe {
            self.context.SetTransform(&transform);
            self.context.FillGeometry(&geometry, &brush, None);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// Outline a shape one device pixel wide, just inside its snapped edge, so
    /// straight edges cover exactly one pixel row.
    pub fn outline_shape(&mut self, shape: &Shape, color: Color) -> Result<(), Error> {
        let placed = shape
            .with_bounds(self.scale.snap_rect(shape.bounds()))
            .inset(self.scale.device_pixel() / 2.0);
        let style = self.device.hairline_style().clone();
        self.draw_outline(&placed, 1.0, color, &style)
    }

    /// Stroke a shape's outline `width` DIPs wide, centred on it. Its edges sit
    /// on pixel boundaries for an even pixel width and on pixel centres for an
    /// odd one, so the flat sides stay crisp.
    pub fn stroke_shape(&mut self, shape: &Shape, width: f32, color: Color) -> Result<(), Error> {
        let mut bounds = self.scale.snap_rect(shape.bounds());
        let physical_width = (width / self.scale.device_pixel()).round() as i32;
        if physical_width % 2 == 1 {
            let half_pixel = self.scale.device_pixel() / 2.0;
            bounds.left += half_pixel;
            bounds.top += half_pixel;
            bounds.right += half_pixel;
            bounds.bottom += half_pixel;
        }
        let style = self.device.glyph_style().clone();
        self.draw_outline(&shape.with_bounds(bounds), width, color, &style)
    }

    /// Run `body` with drawing clipped to `bounds` (bar-local DIPs). The push and
    /// pop are paired here so a caller cannot leave the clip stack unbalanced.
    /// The pop runs even when `body` errors.
    pub fn with_clip(
        &mut self,
        bounds: LogicalRect,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        // ALIASED matches the frame clip so the two nest without a fractional seam.
        let clip = D2D_RECT_F {
            left: self.bar_origin.x + bounds.left,
            top: self.bar_origin.y + bounds.top,
            right: self.bar_origin.x + bounds.right,
            bottom: self.bar_origin.y + bounds.bottom,
        };
        // SAFETY: pushes a clip on the bound device context; balanced by the pop below.
        unsafe {
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        self.clip_depth += 1;
        let body_result = body(self);
        self.clip_depth -= 1;
        // SAFETY: pops the clip unconditionally, even on a body error.
        unsafe {
            self.context.PopAxisAlignedClip();
        }
        body_result
    }

    // ===================
    //  Brushes and placement.
    // ===================

    pub(super) fn solid_brush(&self, color: Color) -> Result<ID2D1Brush, Error> {
        let fill = to_direct2d_color(color);
        // SAFETY: a solid brush on the bound device context.
        let brush =
            unsafe { self.context.CreateSolidColorBrush(&fill, None) }.map_err(draw_error)?;
        brush.cast().map_err(draw_error)
    }

    /// The brush for a fill, in the shape's own space: a gradient runs from
    /// its top (zero) to its bottom (`height`).
    fn fill_brush(&self, fill: Fill, height: f32) -> Result<ID2D1Brush, Error> {
        let (top, bottom) = match fill {
            Fill::Solid(color) => return self.solid_brush(color),
            Fill::VerticalGradient { top, bottom } => (top, bottom),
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
            endPoint: Vector2 { X: 0.0, Y: height },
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

    /// The cached geometry of a shape whose bounds are final, and the
    /// translation that puts it at those bounds in the atlas.
    pub(super) fn place(&self, shape: &Shape) -> Result<(ID2D1Geometry, Matrix3x2), Error> {
        let bounds = shape.bounds();
        let geometry = self.device.shape_cache().borrow_mut().geometry(
            self.device.factory(),
            shape,
            bounds.width(),
            bounds.height(),
        )?;
        let transform = Matrix3x2::translation(
            self.bar_origin.x + bounds.left,
            self.bar_origin.y + bounds.top,
        );
        Ok((geometry, transform))
    }

    fn draw_outline(
        &mut self,
        shape: &Shape,
        width: f32,
        color: Color,
        style: &ID2D1StrokeStyle1,
    ) -> Result<(), Error> {
        let (geometry, transform) = self.place(shape)?;
        let brush = self.solid_brush(color)?;
        // SAFETY: strokes under the placing transform, reset to identity after.
        unsafe {
            self.context.SetTransform(&transform);
            self.context.DrawGeometry(&geometry, &brush, width, style);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }
}
