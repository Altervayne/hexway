//! Drawing the hover card: the popup family's raised panel with its shadow
//! in the margin (premium a rounded gradient plate with its glass lip,
//! console a chamfered plate with neutral corner brackets: a card never
//! holds the focus), then the title and the lines.

// -- Crate Imports --
use super::{CARD_MARGIN, HoverCardLayout, LINE_HEIGHT, TITLE_HEIGHT};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext,
    Shadow, Shape, TextAlignment, TextStyle,
};

/// The console brackets' inset from the corners, and their arms.
const BRACKET_INSET: f32 = 4.0;
const BRACKET_ARM: f32 = 6.0;

/// Draws a laid-out card filling its window.
pub struct HoverCardPainter<'a> {
    layout: &'a HoverCardLayout,
    style: BarStyle,
    palette: &'a Palette,
}

impl<'a> HoverCardPainter<'a> {
    pub fn new(layout: &'a HoverCardLayout, style: BarStyle, palette: &'a Palette) -> HoverCardPainter<'a> {
        HoverCardPainter { layout, style, palette }
    }

    fn panel(&self) -> LogicalRect {
        LogicalRect {
            left: CARD_MARGIN,
            top: CARD_MARGIN,
            right: CARD_MARGIN + self.layout.size.width,
            bottom: CARD_MARGIN + self.layout.size.height,
        }
    }

    fn draw_chrome(&self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let palette = self.palette;
        let panel = self.panel();
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: panel, radius: 8.0 },
            BarStyle::Console => Shape::Chamfer { bounds: panel, cut: 4.0 },
        };
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        let pixel = context.dpi_scale().device_pixel();
        if self.style == BarStyle::Premium {
            let fill = Fill::VerticalGradient {
                top: palette.raised_top,
                bottom: palette.raised_bottom,
            };
            context.fill_shape(&shape, fill)?;
            context.outline_shape(&shape, palette.stroke_subtle)?;
            let lip = LogicalRect {
                left: panel.left + 8.0,
                top: panel.top + pixel,
                right: panel.right - 8.0,
                bottom: panel.top + pixel * 2.0,
            };
            return context.fill_rect(lip, palette.glass_lip);
        }
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_strong)?;
        let (left, top) = (panel.left + BRACKET_INSET, panel.top + BRACKET_INSET);
        let (right, bottom) = (panel.right - BRACKET_INSET, panel.bottom - BRACKET_INSET);
        for (left, top, right, bottom) in [
            (left, top, left + BRACKET_ARM, top + pixel),
            (left, top, left + pixel, top + BRACKET_ARM),
            (right - BRACKET_ARM, bottom - pixel, right, bottom),
            (right - pixel, bottom - BRACKET_ARM, right, bottom),
        ] {
            context.fill_rect(LogicalRect { left, top, right, bottom }, palette.stroke_strong)?;
        }
        Ok(())
    }
}

impl LayerPainter for HoverCardPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.draw_chrome(context)?;
        let palette = self.palette;
        let panel = self.panel();
        let (across, down) = self.layout.padding();
        let mut top = panel.top + down;
        let row = |top: f32, height: f32| LogicalRect {
            left: panel.left + across,
            top,
            right: panel.right - across,
            bottom: top + height,
        };
        if let Some(title) = &self.layout.title {
            context.draw_text(title, TextStyle::BodyStrong, row(top, TITLE_HEIGHT), palette.text_primary, TextAlignment::Leading)?;
            top += TITLE_HEIGHT;
        }
        for (index, line) in self.layout.lines.iter().enumerate() {
            let colour = if index == 0 && self.layout.title.is_none() {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            context.draw_text(line, TextStyle::Caption, row(top, LINE_HEIGHT), colour, TextAlignment::Leading)?;
            top += LINE_HEIGHT;
        }
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
