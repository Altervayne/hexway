//! The content's scroll thumb: shown only while the content overflows, its
//! length the share of the content in view, with a wider grip to drag.

// -- Crate Imports --
use super::SettingsView;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

/// The thumb's width, and its inset from the viewport's right edge.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 4.0;

impl SettingsView {
    /// The scroll thumb, while the content overflows.
    pub(in crate::ui) fn draw_thumb(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let viewport = self.regions().viewport;
        let limit = self.scroll_limit();
        if limit <= 0.0 {
            return Ok(());
        }
        let length = (viewport.height() * viewport.height() / self.layout.height).max(32.0);
        let travel = viewport.height() - length;
        let top = viewport.top + travel * (self.scroll / limit);
        let thumb = LogicalRect {
            left: viewport.right - THUMB_INSET - THUMB_WIDTH,
            top,
            right: viewport.right - THUMB_INSET,
            bottom: top + length,
        };
        context.fill_shape(
            &Shape::RoundedRect {
                bounds: thumb,
                radius: 2.0,
            },
            Fill::Solid(palette.stroke_strong),
        )?;
        let grip = LogicalRect {
            left: thumb.left - 4.0,
            ..thumb
        };
        self.hits.push((grip, Target::Scrollbar));
        Ok(())
    }
}
