//! Edit mode's marks on the Quickbar and the page: each chip's remove glyph
//! in a cell at its right end (every chip widens by the cell in edit mode,
//! so hovering never moves a neighbour), the "+" chip after the last, or a
//! lock where it would be while `config.ini` sets the Quickbar, and the
//! "+ Add" tile at the end of the page.

// -- Crate Imports --
use crate::config::TileSize;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{glyph_edit, glyph_set};
use crate::ui::start::geometry::{CHIP_HEIGHT, CHIP_TOP};
use crate::ui::start::start_menu_copy::ADD_TILE;
use crate::ui::start::{Start, Target};

/// The remove glyph's cell at a chip's right end, and the "+" chip.
pub(super) const REMOVE_CELL: f32 = 20.0;
pub(super) const ADD_CHIP: f32 = 32.0;

impl Start {
    /// How much wider each chip draws: the remove cell, in edit mode.
    pub(super) fn chip_extra(&self) -> f32 {
        if self.band_editable() {
            REMOVE_CELL
        } else {
            0.0
        }
    }

    /// The room the "+" chip or the lock keeps after the chips, in edit mode.
    pub(super) fn band_add_room(&self) -> f32 {
        if self.arrange.editing {
            ADD_CHIP + super::home::CHIP_GAP
        } else {
            0.0
        }
    }

    /// The remove glyph of the chip at `index`, drawn at `chip`'s right end.
    pub(super) fn draw_chip_remove(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        chip: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let cell = LogicalRect {
            left: chip.right - REMOVE_CELL - 4.0,
            top: chip.top + (CHIP_HEIGHT - 16.0) / 2.0,
            right: chip.right - 4.0,
            bottom: chip.top + (CHIP_HEIGHT + 16.0) / 2.0,
        };
        let cross = LogicalRect {
            left: cell.left + 5.0,
            top: cell.top + 3.0,
            right: cell.right - 5.0,
            bottom: cell.bottom - 3.0,
        };
        context.stroke_glyph(
            &glyph_edit::CLOSE,
            cross,
            palette.text_secondary,
            self.finish(),
        )?;
        self.hits.push((cell, Target::ChipRemove(index)));
        Ok(())
    }

    /// The "+" chip at `left`, or the lock there while `config.ini` sets the
    /// Quickbar.
    pub(super) fn draw_band_add(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
    ) -> Result<(), RenderError> {
        let bounds = LogicalRect {
            left,
            top: CHIP_TOP,
            right: left + ADD_CHIP,
            bottom: CHIP_TOP + CHIP_HEIGHT,
        };
        let glyph_box = LogicalRect {
            left: left + 8.0,
            top: CHIP_TOP + 8.0,
            right: left + 24.0,
            bottom: CHIP_TOP + 24.0,
        };
        if !self.band_editable() {
            return context.stroke_glyph(
                &glyph_set::LOCK,
                glyph_box,
                palette.text_secondary,
                self.finish(),
            );
        }
        self.control_plate(
            context,
            palette,
            Target::ChipAdd,
            bounds,
            Some(palette.plate_rest),
            false,
        )?;
        context.stroke_glyph(
            &glyph_edit::PLUS,
            glyph_box,
            palette.text_secondary,
            self.finish(),
        )?;
        self.hits.push((bounds, Target::ChipAdd));
        Ok(())
    }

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
