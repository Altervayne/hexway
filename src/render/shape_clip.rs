//! Drawing clipped to a shape. A rectangular clip cannot cut a hexagon, so
//! the body draws inside a layer masked by the shape's cached geometry,
//! edges antialiased. The layer is popped even when the body fails.

// -- Std Imports --
use std::mem::ManuallyDrop;

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, ID2D1Layer,
};

// -- Crate Imports --
use super::Error;
use super::render_context::RenderContext;
use super::shape::Shape;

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
        let bounds = placed.bounds();
        let parameters = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F {
                left: self.bar_origin.x + bounds.left,
                top: self.bar_origin.y + bounds.top,
                right: self.bar_origin.x + bounds.right,
                bottom: self.bar_origin.y + bounds.bottom,
            },
            geometricMask: ManuallyDrop::new(Some(geometry)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: transform,
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: pushes a layer on the bound device context, with Direct2D
        // managing the layer's resources; `parameters` outlives the call and
        // holds the only reference taken for the mask, released below once the
        // layer is popped. The pop is unconditional.
        unsafe {
            self.context.PushLayer(&parameters, None::<&ID2D1Layer>);
        }
        let body_result = body(self);
        // SAFETY: pops the layer pushed above, even on a body error.
        unsafe {
            self.context.PopLayer();
        }
        drop(ManuallyDrop::into_inner(parameters.geometricMask));
        body_result
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, Error, LogicalRect, RenderDevice, Shape, ShapeAxis};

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
