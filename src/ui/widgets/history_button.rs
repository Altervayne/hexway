//! The History element: a clock-and-return glyph in a square cell beside the
//! bell, with a small accent dot at the glyph's top right while something
//! new is in the history. The dot is ringed in the bar's surface so it reads
//! against the glyph, and is a hexagon in the console style; it never carries
//! a count. A Wide bar gives the element a row with its word.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use super::bell::bell_wide_row;
use crate::config::BarStyle;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::controls::centred_box;
use crate::ui::copy::HISTORY;
use crate::ui::glyphs::history_glyphs::HISTORY as HISTORY_GLYPH;
use crate::ui::instruments::record_parts::draw_dot;
use crate::ui::widget::{Widget, WidgetAction};

/// The glyph's side.
const GLYPH: f32 = 20.0;
/// The dot's side, the ring around it, and where its centre sits from the
/// glyph box's top left.
const PIP: f32 = 6.0;
const PIP_RING: f32 = 1.5;
const PIP_CENTRE: (f32, f32) = (18.0, 2.0);

pub(in crate::ui) struct HistoryButton {
    unseen: Rc<Cell<bool>>,
}

impl HistoryButton {
    pub(in crate::ui) fn new(unseen: Rc<Cell<bool>>) -> HistoryButton {
        HistoryButton { unseen }
    }
}

/// The dot's box and its ring's box (the dot with its ring around it) on a
/// glyph box.
pub(in crate::ui) fn pip_boxes(glyph: LogicalRect) -> (LogicalRect, LogicalRect) {
    let (x, y) = (glyph.left + PIP_CENTRE.0, glyph.top + PIP_CENTRE.1);
    let around = |side: f32| LogicalRect {
        left: x - side / 2.0,
        top: y - side / 2.0,
        right: x + side / 2.0,
        bottom: y + side / 2.0,
    };
    (around(PIP), around(PIP + PIP_RING * 2.0))
}

impl Widget for HistoryButton {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let look = frame.look;
        let palette = look.palette;
        let console = look.spec.is_console();
        let finish = if console { GlyphFinish::Square } else { GlyphFinish::Round };
        let wide = look.spec.is_wide().then(|| bell_wide_row(frame.bounds));
        let lit = wide.is_some() || frame.state.hovered || frame.state.open;
        let ink = if lit { palette.text_primary } else { palette.text_secondary };
        let glyph_box = wide.map_or_else(|| centred_box(frame.bounds, GLYPH), |(glyph, _)| glyph);
        context.stroke_glyph(&HISTORY_GLYPH, glyph_box, ink, finish)?;
        if self.unseen.get() {
            let style = if console { BarStyle::Console } else { BarStyle::Premium };
            // The ring is the colour under the element: a raised plate on
            // islands and on Console's group plates, the strip otherwise.
            let raised = look.spec.is_islands() || console;
            let ring = if raised { palette.surface_raised } else { palette.surface_base };
            let (dot, around) = pip_boxes(glyph_box);
            draw_dot(context, style, (around, around.width()), ring)?;
            draw_dot(context, style, (dot, PIP), palette.accent)?;
        }
        if let Some((_, room)) = wide {
            let words = look.catalog.text(HISTORY);
            context.draw_text(words, TextStyle::Caption, room, ink, TextAlignment::Leading)?;
        }
        Ok(())
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenHistory
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GLYPH, PIP, pip_boxes};
    use crate::render::LogicalRect;

    #[test]
    fn the_dot_sits_at_the_glyphs_top_right_inside_its_ring() {
        let glyph = LogicalRect { left: 10.0, top: 8.0, right: 10.0 + GLYPH, bottom: 8.0 + GLYPH };
        let (dot, ring) = pip_boxes(glyph);
        assert_eq!((dot.width(), dot.height()), (PIP, PIP));
        assert!(ring.left < dot.left && ring.right > dot.right && ring.top < dot.top && ring.bottom > dot.bottom);
        assert!(dot.left > glyph.left + GLYPH / 2.0 && dot.top < glyph.top + GLYPH / 2.0, "the top right quarter");
        assert!(ring.right <= glyph.right + 4.0, "close to the glyph, inside a 40 DIP cell");
    }
}
