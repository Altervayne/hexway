//! The status elements' part of a bar's frame that sits outside their own
//! rects: the media controls' progress line along a horizontal bar's screen
//! edge, its fill worked out for the moment of the paint and kept, so the
//! bar knows when it would next move; and the open plate under the element
//! whose panel is on screen.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use super::spec::ModuleKind;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, RenderContext};
use crate::ui::widgets::{draw_progress, fill_length};

impl Bar {
    /// Draw the progress line of `layout`, if the bar has one and the
    /// session reports a length.
    pub(super) fn draw_progress_line(
        &self,
        context: &mut RenderContext<'_>,
        layout: &BarLayout,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let state = self.status.media.borrow();
        let Some(line) = layout.progress_line.filter(|_| state.shown.is_some()) else {
            return Ok(());
        };
        let timeline = state.shown.as_ref().and_then(|shown| shown.timeline.as_ref());
        let fill = fill_length(timeline, Instant::now(), line.width());
        state.drawn_fill.set(fill);
        match fill {
            Some(fill) => draw_progress(context, line, fill, palette),
            None => Ok(()),
        }
    }

    /// Mark which status element's panel is open on this bar: the quick
    /// settings cluster or the media controls.
    pub fn set_status_panel_open(&mut self, kind: Option<ModuleKind>) -> bool {
        let changed = self.status.panel_open != kind;
        self.status.panel_open = kind;
        changed
    }

    /// Whether the panel of the element of `kind` is open.
    pub(super) fn status_panel_open(&self, kind: ModuleKind) -> bool {
        self.status.panel_open == Some(kind)
    }
}
