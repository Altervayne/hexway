//! The strip's cells that show a size or a choice: a thickness drawn as its
//! stroke at its size (a bar for the pen's family, a wide one for the
//! highlighter, an A for Text, a hexagon for Step), a Mosaic block size as a
//! checker, a toggle on its plate and one segment of Solid and Mosaic. A
//! chosen size lies on a pressed plate; everything fades with the strip.

// -- Crate Imports --
use super::EditorView;
use super::strip::TOGGLE_GLYPH;
use crate::config::{BarStyle, EditorTool};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{centred_box, control_plate, draw_corner_ticks};
use crate::ui::copy::EDITOR_TEXT_SAMPLE;

const THICKNESS_RADIUS: f32 = 6.0;

/// A hexagon of `size` centred on `centre`, flat top and bottom.
pub(super) fn hexagon(centre: (f32, f32), size: (f32, f32)) -> Shape {
    let bounds = LogicalRect {
        left: centre.0 - size.0 / 2.0,
        top: centre.1 - size.1 / 2.0,
        right: centre.0 + size.0 / 2.0,
        bottom: centre.1 + size.1 / 2.0,
    };
    Shape::Hexagon { bounds, point_depth: size.0 / 4.0, axis: ShapeAxis::Horizontal }
}

pub(super) fn centre_of(bounds: LogicalRect) -> (f32, f32) {
    ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0)
}

/// What the strip draws with, and how faded.
pub(super) struct StripLook<'a> {
    pub(super) palette: &'a Palette,
    pub(super) style: BarStyle,
    pub(super) catalog: &'a Catalog,
    pub(super) alpha: f32,
}

impl StripLook<'_> {
    pub(super) fn fade(&self, colour: Color) -> Color {
        colour.with_alpha(colour.alpha * self.alpha)
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        if self.style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round }
    }
}

impl EditorView {
    /// A thickness cell: its plate, and the stroke of the tool's family at
    /// the cell's size.
    pub(super) fn draw_size(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (cell, index): (LogicalRect, usize),
        hot: bool,
    ) -> Result<(), RenderError> {
        let selected = index == self.chosen_thickness();
        self.draw_size_plate(context, look, cell, (selected, hot))?;
        let colour = look.fade(if selected { look.palette.text_primary } else { look.palette.text_secondary });
        let (x, y) = centre_of(cell);
        let bar = |context: &mut RenderContext<'_>, width: f32, height: f32| {
            context.fill_rect(LogicalRect { left: x - width / 2.0, top: y - height / 2.0, right: x + width / 2.0, bottom: y + height / 2.0 }, colour)
        };
        let family = if self.strip_shown() == EditorTool::Select { EditorTool::Pen } else { self.strip_shown() };
        match family {
            EditorTool::Highlighter => bar(context, 22.0, [5.0, 9.0, 14.0][index]),
            EditorTool::Text => {
                let style = [TextStyle::CaptionStrong, TextStyle::BodyStrong, TextStyle::Heading][index];
                context.draw_text(look.catalog.text(EDITOR_TEXT_SAMPLE), style, cell, colour, TextAlignment::Center)
            }
            EditorTool::Step => {
                let width = [12.0, 16.0, 20.0][index];
                context.fill_shape(&hexagon((x, y), (width, width * 0.866)), Fill::Solid(colour))
            }
            _ => bar(context, 16.0, [2.0, 4.0, 8.0][index]),
        }
    }

    /// A Mosaic block size: a checker of 4, 3 or 2 squares a side.
    pub(super) fn draw_block(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (cell, index): (LogicalRect, usize),
        hot: bool,
    ) -> Result<(), RenderError> {
        let selected = self.chosen_block() == index;
        self.draw_size_plate(context, look, cell, (selected, hot))?;
        let colour = look.fade(if selected { look.palette.text_primary } else { look.palette.text_secondary });
        let squares = [4, 3, 2][index];
        let side = 14.0 / squares as f32;
        let (x, y) = centre_of(cell);
        for column in 0..squares {
            for row in (0..squares).filter(|row| (column + row) % 2 == 0) {
                let left = x - 7.0 + column as f32 * side;
                let top = y - 7.0 + row as f32 * side;
                context.fill_rect(LogicalRect { left, top, right: left + side, bottom: top + side }, colour)?;
            }
        }
        Ok(())
    }

    fn draw_size_plate(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        cell: LogicalRect,
        (selected, hot): (bool, bool),
    ) -> Result<(), RenderError> {
        let plate = match (selected, hot) {
            (true, _) => Some(look.palette.surface_pressed),
            (false, true) => Some(look.palette.surface_control),
            _ => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&control_plate(look.style, cell, THICKNESS_RADIUS), Fill::Solid(look.fade(plate)))?;
        }
        Ok(())
    }

    /// A toggle: its plate, outlined, washed in the accent when on, its
    /// glyph and word.
    pub(super) fn draw_toggle(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (bounds, on): (LogicalRect, bool),
        (glyph, key): (&Glyph, TextKey),
        hot: bool,
    ) -> Result<(), RenderError> {
        let palette = look.palette;
        let plate = control_plate(look.style, bounds, 6.0);
        if on {
            context.fill_shape(&plate, Fill::Solid(look.fade(palette.accent_wash)))?;
        } else if hot {
            context.fill_shape(&plate, Fill::Solid(look.fade(palette.surface_control)))?;
        }
        context.outline_shape(&plate, look.fade(if on { palette.accent } else { palette.stroke_subtle }))?;
        let colour = look.fade(if on { palette.text_primary } else { palette.text_secondary });
        let side = LogicalRect { left: bounds.left + 8.0, right: bounds.left + 8.0 + TOGGLE_GLYPH, ..bounds };
        context.stroke_glyph(glyph, centred_box(side, TOGGLE_GLYPH), colour, look.finish())?;
        let text = LogicalRect { left: side.right + 6.0, right: bounds.right - 8.0, ..bounds };
        context.draw_text(look.catalog.text(key), TextStyle::Caption, text, colour, TextAlignment::Leading)
    }

    /// One segment of the Solid and Mosaic pair.
    pub(super) fn draw_segment(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (bounds, key): (LogicalRect, TextKey),
        (selected, hot): (bool, bool),
    ) -> Result<(), RenderError> {
        let palette = look.palette;
        let plate = match (selected, hot) {
            (true, _) => Some(palette.surface_pressed),
            (false, true) => Some(palette.plate_hover),
            _ => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&control_plate(look.style, bounds, 4.0), Fill::Solid(plate))?;
        }
        if selected && look.style == BarStyle::Console {
            draw_corner_ticks(context, palette, bounds)?;
        }
        let colour = if selected { palette.text_primary } else { palette.text_secondary };
        context.draw_text(look.catalog.text(key), TextStyle::Caption, bounds, colour, TextAlignment::Center)
    }
}
