//! The shadow primitive: the silhouettes of a set of shapes, less any cuts
//! taken out of them (`cutout`), recorded into a command list off the
//! frame's target, blurred by the shadow effect, and drawn back at an offset. Leaving the target is not allowed under a pushed
//! clip, so every clip comes off while the silhouettes record. A shadow casts
//! only at a frame's top level, except where it is asked for under the clips
//! open, which go back on before it draws.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D1_COMPOSITE_MODE_SOURCE_OVER;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PRIMITIVE_BLEND_COPY,
    D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_PROPERTY_TYPE_FLOAT,
    D2D1_PROPERTY_TYPE_VECTOR4, D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION, D2D1_SHADOW_PROP_COLOR,
};
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::render_context::{RenderContext, draw_error};
use super::shape::{Shadow, Shape};

impl RenderContext<'_> {
    /// Cast a soft shadow from the silhouettes of `shapes`. Drawn first in a
    /// frame, under what casts it, and only outside any `with_clip`: the
    /// silhouettes are recorded off the frame's target, which a pushed clip
    /// would forbid.
    pub fn draw_shadow(&mut self, shapes: &[Shape], shadow: Shadow) -> Result<(), Error> {
        if !self.clips.is_empty() {
            return Ok(());
        }
        self.cast_shadow(shapes, &[], shadow)
    }

    /// Cast a shadow as `draw_shadow` does, under whatever clips are open:
    /// they come off while the silhouettes record and go back on before the
    /// shadow draws, so the shadow is clipped as anything drawn there is.
    pub fn draw_shadow_in_clips(&mut self, shapes: &[Shape], shadow: Shadow) -> Result<(), Error> {
        self.cast_shadow(shapes, &[], shadow)
    }

    /// Cast the shadow of `shapes` with `cuts` taken out of their
    /// silhouettes, so a hole in what casts it is a hole in the shadow.
    pub(super) fn cast_shadow(&mut self, shapes: &[Shape], cuts: &[Shape], shadow: Shadow) -> Result<(), Error> {
        if shapes.is_empty() {
            return Ok(());
        }
        let mut placed_shapes = Vec::with_capacity(shapes.len());
        for shape in shapes {
            let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
            placed_shapes.push(self.place(&placed)?);
        }
        let mut placed_cuts = Vec::with_capacity(cuts.len());
        for cut in cuts {
            placed_cuts.push(self.place(&cut.with_bounds(self.scale.snap_rect(cut.bounds())))?);
        }
        let silhouette = self.solid_brush(Color::from_rgb8(0, 0, 0))?;
        let clear = self.solid_brush(Color::TRANSPARENT)?;
        let effect = self.device.shadow_effect();
        let blur_deviation = (shadow.blur / 2.0).to_ne_bytes();
        let color = shadow.color;
        let color_bytes: Vec<u8> = [color.red, color.green, color.blue, color.alpha]
            .iter()
            .flat_map(|channel| channel.to_ne_bytes())
            .collect();
        let offset = Vector2 {
            X: shadow.offset.x,
            Y: shadow.offset.y,
        };

        // SAFETY: the open clips, innermost first, then the frame clip come off
        // while the silhouettes record into a command list, and go back on in
        // their order before the shadow draws; the target returns to the
        // frame's bitmap in between. The effect drops its input after the
        // draw so the command list does not outlive the frame.
        unsafe {
            let command_list = self.context.CreateCommandList().map_err(draw_error)?;
            for _ in 0..=self.clips.len() {
                self.context.PopAxisAlignedClip();
            }
            self.context.SetTarget(&command_list);
            for (geometry, transform) in &placed_shapes {
                self.context.SetTransform(transform);
                self.context.FillGeometry(geometry, &silhouette, None);
            }
            // A cut copies transparency over the silhouettes rather than
            // blending onto them; the blend goes back before anything else.
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            for (geometry, transform) in &placed_cuts {
                self.context.SetTransform(transform);
                self.context.FillGeometry(geometry, &clear, None);
            }
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.context.SetTransform(&Matrix3x2::identity());
            self.context.SetTarget(self.target);
            for clip in std::iter::once(&self.frame_clip).chain(&self.clips) {
                self.context.PushAxisAlignedClip(clip, D2D1_ANTIALIAS_MODE_ALIASED);
            }
            command_list.Close().map_err(draw_error)?;

            effect.SetInput(0, &command_list, true);
            effect
                .SetValue(
                    D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32,
                    D2D1_PROPERTY_TYPE_FLOAT,
                    &blur_deviation,
                )
                .map_err(draw_error)?;
            effect
                .SetValue(
                    D2D1_SHADOW_PROP_COLOR.0 as u32,
                    D2D1_PROPERTY_TYPE_VECTOR4,
                    &color_bytes,
                )
                .map_err(draw_error)?;
            let output = effect.GetOutput().map_err(draw_error)?;
            self.context.DrawImage(
                &output,
                Some(&offset),
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            effect.SetInput(0, None, false);
        }
        Ok(())
    }
}
