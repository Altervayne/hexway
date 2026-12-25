//! Drawing the History panel: the chrome, the header with "Recent" and its
//! link, then each row in view (`draw_row`) and the scroll thumb while rows
//! are hidden; with nothing in the history, the hexagon with its clock and
//! the two lines that say so.

// -- Crate Imports --
use super::draw_row::glyph_finish;
use super::layout::{self, EMPTY, HEADER, WIDTH, rect};
use super::{HistoryPanel, Target, shifted};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext,
    Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, draw_focus_ring, draw_press_plate};
use crate::ui::copy::{HISTORY_NOTHING, HISTORY_OPEN_WINDOW, HISTORY_RECENT};
use crate::ui::glyphs::glyph_edit::CHEVRON_RIGHT;
use crate::ui::glyphs::history_glyphs::HISTORY;

/// The empty body's hexagon, and the gaps and lines around it.
const EMPTY_HEXAGON: (f32, f32) = (40.0, 34.0);
const EMPTY_GAP: f32 = 8.0;
const EMPTY_LINE: f32 = 20.0;
const HINT_LINE: f32 = 16.0;

/// Draws one frame of the panel.
pub struct HistoryPainter<'a> {
    panel: &'a HistoryPanel,
    palette: &'a Palette,
}

impl HistoryPanel {
    /// The painter for a frame of the panel in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> HistoryPainter<'a> {
        HistoryPainter { panel: self, palette: self.frame.ground_palette(palette) }
    }

    /// Whether its outline is one glass can be cut to.
    pub(in crate::ui::status) fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        glyph_finish(self.style)
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let panel = self.frame.panel_rect(self.panel_size());
        let origin = LogicalPoint { x: panel.left, y: panel.top };
        self.frame.draw_under(context, palette, self.style, panel)?;
        self.draw_header(context, palette, origin)?;
        if self.feed.rows.is_empty() {
            self.draw_empty(context, palette, origin)?;
        } else {
            for slot in 0..self.shown() {
                self.draw_row(context, palette, origin, slot)?;
            }
            self.draw_thumb(context, palette, origin)?;
        }
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_header(&self, context: &mut RenderContext<'_>, palette: &Palette, origin: LogicalPoint) -> Result<(), RenderError> {
        let link_place = layout::link(self.link_words);
        let link = shifted(link_place, origin);
        let heading = shifted(rect(16.0, 0.0, link_place.left - 24.0, HEADER), origin);
        context.draw_text(self.catalog.text(HISTORY_RECENT), TextStyle::Heading, heading, palette.text_primary, TextAlignment::Leading)?;
        let look = PressLook {
            hovered: self.hovered == Some(Target::Link),
            pressed: self.pressed == Some(Target::Link),
            disabled: false,
        };
        draw_press_plate(context, palette, self.style, link, look)?;
        if self.ring && self.link_focus {
            draw_focus_ring(context, palette, self.style, link, 6.0)?;
        }
        let ink = if look.hovered || look.pressed { palette.text_primary } else { palette.text_secondary };
        let words = LogicalRect { left: link.left + 6.0, right: link.left + 6.0 + self.link_words + 1.0, ..link };
        context.draw_text(self.catalog.text(HISTORY_OPEN_WINDOW), TextStyle::Caption, words, ink, TextAlignment::Leading)?;
        let chevron = LogicalRect { left: link.right - 6.0 - layout::CHEVRON, right: link.right - 6.0, ..centred_box(link, layout::CHEVRON) };
        context.stroke_glyph(&CHEVRON_RIGHT, chevron, ink, self.finish())
    }

    fn draw_empty(&self, context: &mut RenderContext<'_>, palette: &Palette, origin: LogicalPoint) -> Result<(), RenderError> {
        let hint_height = HINT_LINE * self.hint.len() as f32;
        let block = EMPTY_HEXAGON.1 + EMPTY_GAP + EMPTY_LINE + EMPTY_GAP + hint_height;
        let mut top = HEADER + (EMPTY - block) / 2.0;
        let hexagon = rect((WIDTH - EMPTY_HEXAGON.0) / 2.0, top, EMPTY_HEXAGON.0, EMPTY_HEXAGON.1);
        let shape = Shape::Hexagon { bounds: shifted(hexagon, origin), point_depth: 10.0, axis: ShapeAxis::Horizontal };
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.stroke_glyph(&HISTORY, centred_box(shifted(hexagon, origin), 20.0), palette.text_tertiary, self.finish())?;
        top += EMPTY_HEXAGON.1 + EMPTY_GAP;
        let line = shifted(rect(16.0, top, WIDTH - 32.0, EMPTY_LINE), origin);
        context.draw_text(self.catalog.text(HISTORY_NOTHING), TextStyle::Body, line, palette.text_secondary, TextAlignment::Center)?;
        top += EMPTY_LINE + EMPTY_GAP;
        for words in &self.hint {
            let line = shifted(rect(16.0, top, WIDTH - 32.0, HINT_LINE), origin);
            context.draw_text(words, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Center)?;
            top += HINT_LINE;
        }
        Ok(())
    }

    fn draw_thumb(&self, context: &mut RenderContext<'_>, palette: &Palette, origin: LogicalPoint) -> Result<(), RenderError> {
        let Some(thumb) = layout::thumb(self.feed.rows.len(), self.shown(), self.first_row) else {
            return Ok(());
        };
        let thumb = shifted(thumb, origin);
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: thumb, radius: 2.0 },
            BarStyle::Console => Shape::Rect(thumb),
        };
        context.fill_shape(&shape, Fill::Solid(palette.stroke_strong))
    }
}

impl LayerPainter for HistoryPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.panel.draw(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
