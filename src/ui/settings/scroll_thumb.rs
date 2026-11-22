//! The content's scroll thumb: shown only while the content overflows, its
//! length the share of the content in view, with a wider grip to drag.

// -- Crate Imports --
use super::SettingsView;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::converter::{dragged_scroll, thumb_span};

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
        let Some((offset, length)) = thumb_span(viewport.height(), self.scroll, limit) else {
            return Ok(());
        };
        let top = viewport.top + offset;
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

    /// Take the thumb at a press `y` (in the window), keeping how far below
    /// its top it was grabbed so a drag does not jump it under the pointer.
    pub(in crate::ui) fn thumb_grab_at(&mut self, y: f32) {
        let viewport = self.regions().viewport;
        let top = thumb_span(viewport.height(), self.scroll, self.scroll_limit()).map_or(0.0, |(top, _)| top);
        self.thumb_grab = y - viewport.top - top;
    }

    /// The scroll a drag of the held thumb to the pointer at `y` asks for.
    pub(in crate::ui) fn thumb_drag_scroll(&self, y: f32) -> f32 {
        let viewport = self.regions().viewport;
        let limit = self.scroll_limit();
        let Some((_, length)) = thumb_span(viewport.height(), 0.0, limit) else {
            return 0.0;
        };
        dragged_scroll(viewport.height(), limit, length, y - viewport.top - self.thumb_grab).round()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SettingsView;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::converter::thumb_span;
    use crate::ui::settings::test_model::model_on_screens;

    fn view(scroll: f32) -> SettingsView {
        let settings = model_on_screens(&Default::default(), 1);
        let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
        view.layout.height = view.regions().viewport.height() * 3.0;
        view.scroll = scroll;
        view
    }

    #[test]
    fn a_press_anywhere_on_the_thumb_does_not_move_the_content() {
        for scroll in [0.0, 150.0, 400.0] {
            let mut view = view(scroll);
            let viewport = view.regions().viewport;
            let (top, length) = thumb_span(viewport.height(), scroll, view.scroll_limit()).expect("a thumb");
            for grab in [0.0, length / 2.0, length] {
                let y = viewport.top + top + grab;
                view.thumb_grab_at(y);
                assert!((view.thumb_drag_scroll(y) - scroll).abs() <= 1.0, "grab {grab} at {scroll} jumped");
            }
        }
    }

    #[test]
    fn a_drag_of_content_that_fits_asks_for_no_scroll() {
        let mut view = view(0.0);
        view.layout.height = view.regions().viewport.height();
        assert_eq!(view.thumb_drag_scroll(300.0), 0.0);
        view.layout.height = 10.0;
        assert_eq!(view.thumb_drag_scroll(300.0), 0.0);
    }

    #[test]
    fn a_drag_moves_the_content_by_the_thumb_ratio() {
        let mut view = view(0.0);
        let viewport = view.regions().viewport;
        let limit = view.scroll_limit();
        let (_, length) = thumb_span(viewport.height(), 0.0, limit).expect("a thumb");
        let y = viewport.top + length / 2.0;
        view.thumb_grab_at(y);
        let travel = viewport.height() - length;
        let moved = view.thumb_drag_scroll(y + travel / 2.0);
        assert!((moved - limit / 2.0).abs() <= 1.0, "half the travel is half the content: {moved}");
        assert_eq!(view.thumb_drag_scroll(y + 5000.0), limit, "clamped at the foot");
        assert_eq!(view.thumb_drag_scroll(y - 5000.0), 0.0, "clamped at the head");
    }
}
