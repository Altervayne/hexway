//! Drawing a scene laid out in its own coordinates into a rectangle of the
//! window: for the duration of the body the origin moves so the scene's
//! `origin` lands at the viewport's top-left, and drawing is clipped to the
//! viewport. Outside any clip the viewport replaces the frame's clip rather
//! than nesting under it, so a shadow still draws inside; within a clip it
//! nests, and a shadow there is refused as under any clip. The origin moves
//! by whole device pixels, so snapping in the scene snaps on screen.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED;

// -- Crate Imports --
use super::Error;
use super::geometry::{LogicalPoint, LogicalRect};
use super::render_context::RenderContext;

impl RenderContext<'_> {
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
        let replaces = self.clip_depth == 0;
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
            self.clip_depth += 1;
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
            self.clip_depth -= 1;
        }
        body_result
    }
}
