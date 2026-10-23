//! Edit mode's "+ Add" tile at the page's first free cell: a medium plate
//! with its frame, the plus and its word.

// -- Crate Imports --
use crate::config::TileSize;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::Start;
use crate::ui::start::start_menu_copy::ADD_TILE;

impl Start {
    /// The "+ Add" tile in `bounds`.
    pub(super) fn draw_add_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shape = self.tile_shape(bounds, TileSize::Medium);
        context.fill_shape(&shape, Fill::Solid(palette.plate_rest))?;
        context.outline_shape(&shape, palette.stroke_strong)?;
        let center = (bounds.left + bounds.right) / 2.0;
        let glyph = LogicalRect {
            left: center - 12.0,
            top: bounds.top + 18.0,
            right: center + 12.0,
            bottom: bounds.top + 42.0,
        };
        context.stroke_glyph(
            &glyph_edit::PLUS,
            glyph,
            palette.text_secondary,
            self.finish(),
        )?;
        let label = LogicalRect {
            left: bounds.left + 4.0,
            top: bounds.top + 52.0,
            right: bounds.right - 4.0,
            bottom: bounds.top + 70.0,
        };
        let text = self.styled(self.text(ADD_TILE));
        context.draw_text(
            &text,
            TextStyle::Caption,
            label,
            palette.text_primary,
            TextAlignment::Center,
        )
    }
}
