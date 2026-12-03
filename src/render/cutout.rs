//! Holes in what a frame has drawn: a shape filled with transparency that
//! replaces the pixels under it instead of blending onto them, so the window
//! shows through where the shape lies, its edge antialiased. The shadow of a
//! shape with a hole takes the same hole out of its silhouette.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::{D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER};
use windows_numerics::Matrix3x2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::render_context::RenderContext;
use super::shape::{Shadow, Shape};

impl RenderContext<'_> {
    /// Clear `shape`, its box snapped to device pixels, to transparency over
    /// everything drawn so far; what draws after it draws over the hole.
    pub fn cut_out(&mut self, shape: &Shape) -> Result<(), Error> {
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let (geometry, transform) = self.place(&placed)?;
        let clear = self.solid_brush(Color::TRANSPARENT)?;
        // SAFETY: a fill under the placing transform with the copy blend, the
        // transform and the blend put back at once so neither leaks into the
        // next primitive.
        unsafe {
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            self.context.SetTransform(&transform);
            self.context.FillGeometry(&geometry, &clear, None);
            self.context.SetTransform(&Matrix3x2::identity());
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        Ok(())
    }

    /// Cast a soft shadow as `draw_shadow` does, from the silhouettes of
    /// `shapes` with `cuts` taken out of them.
    pub fn draw_shadow_with_cuts(&mut self, shapes: &[Shape], cuts: &[Shape], shadow: Shadow) -> Result<(), Error> {
        if !self.clips.is_empty() {
            return Ok(());
        }
        self.cast_shadow(shapes, cuts, shadow)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, Fill, LogicalPoint, LogicalRect, RenderDevice, Shadow, Shape};

    fn square(left: f32, top: f32, side: f32) -> LogicalRect {
        LogicalRect { left, top, right: left + side, bottom: top + side }
    }

    /// The alpha of the pixel at (`x`, `y`) in a `side` square.
    fn alpha(bytes: &[u8], side: usize, x: usize, y: usize) -> u8 {
        bytes[(y * side + x) * 4 + 3]
    }

    #[test]
    fn a_cut_clears_what_lies_under_it_and_what_draws_after_shows() {
        let device = RenderDevice::new().expect("a render device");
        let white = Color::from_rgb8(255, 255, 255);
        let drawn = device
            .draw_pixels(32, 96, |context| {
                context.fill_rect(square(0.0, 0.0, 32.0), white)?;
                context.cut_out(&Shape::RoundedRect { bounds: square(8.0, 8.0, 16.0), radius: 8.0 })?;
                context.fill_rect(square(14.0, 14.0, 4.0), white)
            })
            .expect("drawn");
        let bytes = drawn.bytes();
        assert_eq!(alpha(bytes, 32, 2, 2), 255, "outside the cut");
        assert_eq!(alpha(bytes, 32, 11, 16), 0, "inside the cut");
        assert_eq!(alpha(bytes, 32, 15, 15), 255, "drawn after the cut");
        assert!((0..32).any(|x| (1..255).contains(&alpha(bytes, 32, x, 9))), "an antialiased rim");
        let after = device
            .draw_pixels(8, 96, |context| context.fill_rect(square(0.0, 0.0, 8.0), white.with_alpha(0.5)))
            .expect("drawn");
        assert!((120..=135).contains(&alpha(after.bytes(), 8, 4, 4)), "the next frame blends again");
    }

    #[test]
    fn a_shadow_with_a_cut_has_the_same_hole() {
        let device = RenderDevice::new().expect("a render device");
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 0.0 }, blur: 1.0, color: Color::from_rgb8(0, 0, 0) };
        let plate = [Shape::Rect(square(4.0, 4.0, 56.0))];
        let hole = [Shape::RoundedRect { bounds: square(16.0, 16.0, 32.0), radius: 16.0 }];
        let drawn = device
            .draw_pixels(64, 96, |context| context.draw_shadow_with_cuts(&plate, &hole, shadow))
            .expect("drawn");
        let bytes = drawn.bytes();
        assert!(alpha(bytes, 64, 8, 8) > 200, "under the plate");
        assert!(alpha(bytes, 64, 32, 32) < 8, "under the hole");
        let plain = device
            .draw_pixels(64, 96, |context| context.draw_shadow(&plate, shadow))
            .expect("drawn");
        assert!(alpha(plain.bytes(), 64, 32, 32) > 200, "no cut, no hole");
        let filled = device
            .draw_pixels(8, 96, |context| context.fill_shape(&Shape::Rect(square(0.0, 0.0, 8.0)), Fill::Solid(Color::from_rgb8(0, 0, 0))))
            .expect("drawn");
        assert_eq!(alpha(filled.bytes(), 8, 4, 4), 255, "the blend is back after the shadow");
    }
}
