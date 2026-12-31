//! Drawing a scene laid out in its own coordinates into a rectangle of the
//! window: for the duration of the body the origin moves so the scene's
//! `origin` lands at the viewport's top-left, and drawing is clipped to the
//! viewport. Outside any clip the viewport replaces the frame's clip rather
//! than nesting under it, so a shadow still draws inside; within a clip it
//! nests, and a shadow there is refused as under any clip. The origin moves
//! by whole device pixels, so snapping in the scene snaps on screen.
//! A reduced scope draws a scene smaller by lowering the frame's DPI, so it
//! is rasterized at its own size and snaps to the same device pixels.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED;

// -- Crate Imports --
use super::Error;
use super::geometry::{LogicalPoint, LogicalRect};
use super::render_context::RenderContext;

impl RenderContext<'_> {
    /// Run `body` with every DIP it draws in `factor` times as large: a
    /// scene too wide for its room, drawn whole. Coordinates inside are the
    /// ones outside divided by `factor`. The scale comes back even when
    /// `body` errors.
    pub fn with_reduced(
        &mut self,
        factor: f32,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if factor == 1.0 {
            return body(self);
        }
        let (mut across, mut down) = (0.0, 0.0);
        // SAFETY: reads the bound device context's DPI into two locals.
        unsafe { self.context.GetDpi(&mut across, &mut down) };
        let (bar_origin, scale, frame_clip) = (self.bar_origin, self.scale, self.frame_clip);
        let clips = self.clips.clone();
        // The clips already pushed stay where they are on screen; the stored
        // ones are restated in the new units for what pushes them again.
        let restated = |clip: D2D_RECT_F| D2D_RECT_F {
            left: clip.left / factor,
            top: clip.top / factor,
            right: clip.right / factor,
            bottom: clip.bottom / factor,
        };
        self.bar_origin = LogicalPoint { x: bar_origin.x / factor, y: bar_origin.y / factor };
        self.scale = scale.reduced(factor);
        self.frame_clip = restated(frame_clip);
        self.clips = clips.iter().copied().map(restated).collect();
        // SAFETY: a DPI on the bound device context, put back below.
        unsafe { self.context.SetDpi(across * factor, down * factor) };
        let body_result = body(self);
        // SAFETY: restores the DPI the scope found, even on a body error.
        unsafe { self.context.SetDpi(across, down) };
        (self.bar_origin, self.scale, self.frame_clip, self.clips) = (bar_origin, scale, frame_clip, clips);
        body_result
    }

    /// Run `body` drawing the scene point `origin` at the top-left of
    /// `viewport` (bar-local DIPs), clipped to `viewport`. The clip and the
    /// origin come back even when `body` errors.
    pub fn with_viewport(
        &mut self,
        viewport: LogicalRect,
        origin: LogicalPoint,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let viewport = self.scale.snap_rect(viewport);
        let clip = D2D_RECT_F {
            left: self.bar_origin.x + viewport.left,
            top: self.bar_origin.y + viewport.top,
            right: self.bar_origin.x + viewport.right,
            bottom: self.bar_origin.y + viewport.bottom,
        };
        let replaces = self.clips.is_empty();
        let frame_clip = self.frame_clip;
        // SAFETY: outside any clip the frame's clip is the only one pushed, so
        // it comes off and the viewport goes on in its place; within a clip
        // the viewport nests. Both are undone below in reverse.
        unsafe {
            if replaces {
                self.context.PopAxisAlignedClip();
            }
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        if replaces {
            self.frame_clip = clip;
        } else {
            self.clips.push(clip);
        }
        let bar_origin = self.bar_origin;
        self.bar_origin = LogicalPoint {
            x: bar_origin.x + self.scale.snap(viewport.left - origin.x),
            y: bar_origin.y + self.scale.snap(viewport.top - origin.y),
        };
        let body_result = body(self);
        self.bar_origin = bar_origin;
        // SAFETY: pops the viewport, then puts the frame's clip back when the
        // viewport had replaced it, even on a body error.
        unsafe {
            self.context.PopAxisAlignedClip();
            if replaces {
                self.context
                    .PushAxisAlignedClip(&frame_clip, D2D1_ANTIALIAS_MODE_ALIASED);
            }
        }
        if replaces {
            self.frame_clip = frame_clip;
        } else {
            self.clips.pop();
        }
        body_result
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, LogicalPoint, LogicalRect, RenderDevice};

    #[test]
    fn a_reduced_scene_draws_smaller_and_the_scale_comes_back() {
        let device = RenderDevice::new().expect("a render device");
        let white = Color::from_rgb8(255, 255, 255);
        let square = |left: f32, side: f32| LogicalRect { left, top: left, right: left + side, bottom: left + side };
        for dpi in [96, 144, 192] {
            let drawn = device
                .draw_pixels(200, dpi, |context| {
                    context.with_reduced(0.5, |context| {
                        assert_eq!(context.dpi_scale().logical_to_physical(96.0), dpi as i32 / 2);
                        context.with_viewport(square(0.0, 40.0), LogicalPoint { x: 0.0, y: 0.0 }, |context| {
                            context.fill_rect(square(0.0, 80.0), white)
                        })
                    })?;
                    context.fill_rect(square(40.0, 8.0), white)
                })
                .expect("drawn");
            let inked = |x: u32, y: u32| drawn.bytes()[(y * 200 + x) as usize * 4 + 3] > 0;
            let pixels = |logical: f32| (logical * dpi as f32 / 96.0).round() as u32;
            assert!(inked(pixels(20.0) - 1, 0) && !inked(pixels(20.0), 0), "{dpi}: half the size, still clipped");
            assert!(inked(pixels(40.0), pixels(40.0)) && !inked(pixels(48.0), pixels(48.0)), "{dpi}: true size after");
        }
    }
}
