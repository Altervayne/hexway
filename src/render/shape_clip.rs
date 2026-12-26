//! Drawing clipped to a shape or a path. A rectangular clip cannot cut a
//! hexagon, so the body draws inside a layer masked by the geometry, edges
//! antialiased. A run that goes on past an edge fades out there: its layer is
//! masked by stops across it, whatever it stands on. The layer is popped even
//! when the body fails.

// -- Std Imports --
use std::mem::ManuallyDrop;

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, ID2D1Brush, ID2D1Geometry,
    ID2D1Layer,
};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::canvas_path::OwnedPath;
use super::geometry::LogicalRect;
use super::render_context::{RenderContext, draw_error};
use super::shape::Shape;
use super::stops::Stop;

impl RenderContext<'_> {
    /// Run `body` with drawing clipped to `shape` (bar-local DIPs, its box
    /// snapped to device pixels). The push and pop are paired here so a
    /// caller cannot leave the layer stack unbalanced.
    pub fn with_shape_clip(
        &mut self,
        shape: &Shape,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let (geometry, transform) = self.place(&placed)?;
        self.in_layer(self.on_surface(placed.bounds()), (Some(geometry), transform), None, body)
    }

    /// Run `body` with drawing clipped to `bounds` and as strong, across them,
    /// as the alpha of `stops`.
    pub fn with_fade_across(
        &mut self,
        bounds: LogicalRect,
        stops: &[Stop],
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let bounds = self.scale.snap_rect(bounds);
        let at = |x: f32| Vector2 { X: self.bar_origin.x + x, Y: 0.0 };
        let brush = self.stops_brush(stops, (at(bounds.left), at(bounds.right)))?;
        self.in_layer(self.on_surface(bounds), (None, Matrix3x2::identity()), Some(brush), body)
    }

    /// Run `body` with drawing clipped to `path`'s figures (bar-local DIPs,
    /// unsnapped).
    pub fn with_path_clip(
        &mut self,
        path: &OwnedPath,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let geometry = path.geometry(self.device.factory())?.cast().map_err(draw_error)?;
        let transform = Matrix3x2::translation(self.bar_origin.x, self.bar_origin.y);
        // The mask alone says where the clip ends.
        let everywhere = D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX };
        self.in_layer(everywhere, (Some(geometry), transform), None, body)
    }

    /// `bounds` where the bar stands on the surface.
    fn on_surface(&self, bounds: LogicalRect) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.bar_origin.x + bounds.left,
            top: self.bar_origin.y + bounds.top,
            right: self.bar_origin.x + bounds.right,
            bottom: self.bar_origin.y + bounds.bottom,
        }
    }

    fn in_layer(
        &mut self,
        inside: D2D_RECT_F,
        (mask, transform): (Option<ID2D1Geometry>, Matrix3x2),
        brush: Option<ID2D1Brush>,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let parameters = D2D1_LAYER_PARAMETERS1 {
            contentBounds: inside,
            geometricMask: ManuallyDrop::new(mask),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: transform,
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(brush),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: pushes a layer on the bound device context, with Direct2D
        // managing the layer's resources; `parameters` outlives the call and
        // holds the only references taken for the mask and the brush, released
        // below once the layer is popped. The pop is unconditional.
        unsafe {
            self.context.PushLayer(&parameters, None::<&ID2D1Layer>);
        }
        let body_result = body(self);
        // SAFETY: pops the layer pushed above, even on a body error.
        unsafe {
            self.context.PopLayer();
        }
        drop(ManuallyDrop::into_inner(parameters.geometricMask));
        drop(ManuallyDrop::into_inner(parameters.opacityBrush));
        body_result
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, Error, LogicalRect, RenderDevice, Shape, ShapeAxis};

    #[test]
    fn a_run_fades_out_at_an_edge_and_nothing_is_painted_there_instead() {
        let device = RenderDevice::new().expect("a render device");
        let white = Color::from_rgb8(255, 255, 255);
        let stops = [(0.0, white.with_alpha(0.0)), (0.5, white), (1.0, white)];
        let drawn = device
            .draw_pixels(SIDE, 96, |context| {
                context.with_fade_across(whole(), &stops, |context| context.fill_shape(&Shape::Rect(whole()), crate::render::Fill::Solid(white)))
            })
            .expect("drawn");
        let alpha = |x: usize| drawn.bytes()[(16 * SIDE as usize + x) * 4 + 3];
        assert!(alpha(0) < 12 && (90..170).contains(&alpha(8)) && alpha(20) == 255, "{} {} {}", alpha(0), alpha(8), alpha(20));
    }

    const SIDE: u32 = 32;

    fn whole() -> LogicalRect {
        LogicalRect { left: 0.0, top: 0.0, right: SIDE as f32, bottom: SIDE as f32 }
    }

    fn alpha_at(pixels: &crate::platform::ImagePixels, x: u32, y: u32) -> u8 {
        pixels.bytes()[((y * SIDE + x) * 4 + 3) as usize]
    }

    #[test]
    fn a_fill_inside_a_hexagon_clip_stops_at_the_hexagon_and_the_clip_ends_with_the_body() {
        let device = RenderDevice::new().expect("a render device");
        let hexagon = Shape::Hexagon { bounds: whole(), point_depth: 8.0, axis: ShapeAxis::Horizontal };
        let white = Color::from_rgb8(255, 255, 255);
        let drawn = device
            .draw_pixels(SIDE, 96, |context| {
                context.with_shape_clip(&hexagon, |context| context.fill_rect(whole(), white))?;
                // After the clip, a fill reaches the corner the hexagon cut.
                let corner = LogicalRect { left: 0.0, top: 0.0, right: 2.0, bottom: 2.0 };
                context.fill_rect(corner, Color::from_rgb8(255, 0, 0))
            })
            .expect("drawn");
        assert_eq!(alpha_at(&drawn, 16, 16), 255, "inside the hexagon");
        assert_eq!(alpha_at(&drawn, 16, 1), 255, "on its flat top");
        assert_eq!(alpha_at(&drawn, 3, 3), 0, "the hexagon cuts the top-left corner");
        assert_eq!(alpha_at(&drawn, 29, 29), 0, "and the bottom-right one");
        assert_eq!(alpha_at(&drawn, 0, 0), 255, "a fill after the clip is not cut");
    }

    #[test]
    fn the_clip_is_popped_when_the_body_fails() {
        let device = RenderDevice::new().expect("a render device");
        let hexagon = Shape::Hexagon { bounds: whole(), point_depth: 8.0, axis: ShapeAxis::Horizontal };
        let drawn = device
            .draw_pixels(SIDE, 96, |context| {
                let failed = context.with_shape_clip(&hexagon, |_| Err(Error::DrawFailed(1)));
                assert!(matches!(failed, Err(Error::DrawFailed(1))));
                context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: 2.0, bottom: 2.0 }, Color::from_rgb8(255, 0, 0))
            })
            .expect("drawn");
        assert_eq!(alpha_at(&drawn, 0, 0), 255, "drawing carries on unclipped");
    }
}
