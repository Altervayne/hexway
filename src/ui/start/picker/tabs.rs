//! The picker's Glyphs tab (Hexway's glyphs, Letters, and the plate colours)
//! and its Recent tab (the pictures picked lately). The account's has no
//! plates, and its Letters come from the alias alone: with none they are off
//! and say why, never spelling the Windows name.

// -- Crate Imports --
use super::PickerHit;
use super::draw::{CELL, PADDING, PANEL_WIDTH, PITCH, rect};
use super::input::PLATES;
use crate::config::{TileAppearance, TileIcon};
use crate::render::theme::{Palette, object_colour};
use crate::render::{
    Error as RenderError, Fill, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS;
use crate::ui::start::Start;
use crate::ui::start::account::account_words::LETTERS_NEED_NAME;
use crate::ui::start::start_menu_copy::{LETTERS, NO_PLATE, NOTHING_PICKED, PLATE};
use crate::ui::start::tile_face::{PictureFit, picture_request};

impl Start {
    pub(super) fn draw_glyphs_tab(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        look: &TileAppearance,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let chosen = match &look.icon {
            Some(TileIcon::Glyph(token)) => Some(token.as_str()),
            _ => None,
        };
        for (index, (token, glyph)) in GLYPH_TOKENS.iter().enumerate() {
            let cell = rect(
                left + (index % 8) as f32 * PITCH,
                top + 4.0 + (index / 8) as f32 * PITCH,
                CELL,
                CELL,
            );
            self.cell(
                context,
                palette,
                cell,
                chosen == Some(*token),
                PickerHit::Glyph(index),
            )?;
            let inset = rect(cell.left + 8.0, cell.top + 8.0, 24.0, 24.0);
            context.stroke_glyph(glyph, inset, palette.text_secondary, self.finish())?;
        }
        let letters_top = top + 4.0 + 3.0 * PITCH;
        let letters = rect(left, letters_top, 96.0, 28.0);
        if self.picking_for_account() {
            return self.draw_account_letters(context, palette, letters);
        }
        self.button(
            context,
            palette,
            letters,
            self.text(LETTERS),
            PickerHit::Letters,
        )?;
        context.draw_text(
            self.text(PLATE),
            TextStyle::Label,
            rect(left, letters_top + 40.0, 120.0, 16.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let plates_top = letters_top + 60.0;
        let none = rect(left, plates_top, CELL, CELL);
        self.cell(
            context,
            palette,
            none,
            look.plate.is_none(),
            PickerHit::Plate(0),
        )?;
        context.draw_text(
            self.text(NO_PLATE),
            TextStyle::Label,
            none,
            palette.text_secondary,
            TextAlignment::Center,
        )?;
        for (index, name) in PLATES.iter().enumerate() {
            let cell = rect(left + (index + 1) as f32 * PITCH, plates_top, CELL, CELL);
            let chosen = look
                .plate
                .as_deref()
                .is_some_and(|plate| plate.eq_ignore_ascii_case(name));
            self.cell(context, palette, cell, chosen, PickerHit::Plate(index + 1))?;
            let swatch = Shape::Hexagon {
                bounds: rect(cell.left + 4.0, cell.top + 6.0, 32.0, 28.0),
                point_depth: 8.0,
                axis: ShapeAxis::Horizontal,
            };
            let colour = object_colour(name).unwrap_or(palette.surface_control);
            context.fill_shape(&swatch, Fill::Solid(colour))?;
        }
        Ok(())
    }

    /// The account's Letters: the alias's, or off with its reason.
    fn draw_account_letters(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        letters: crate::render::LogicalRect,
    ) -> Result<(), RenderError> {
        if self.alias_letters().is_some() {
            return self.button(context, palette, letters, self.text(LETTERS), PickerHit::Letters);
        }
        let plate = Shape::RoundedRect { bounds: letters, radius: 6.0 };
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_subtle)?;
        context.draw_text(self.text(LETTERS), TextStyle::Caption, letters, palette.text_disabled, TextAlignment::Center)?;
        let note = rect(letters.right + 12.0, letters.top, PANEL_WIDTH - PADDING * 2.0 - letters.width() - 12.0, letters.height());
        let words = self.text(LETTERS_NEED_NAME);
        context.draw_text(words, TextStyle::Caption, note, palette.text_tertiary, TextAlignment::Leading)
    }

    pub(super) fn draw_recent_tab(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        if self.picker.recent.is_empty() {
            return context.draw_text(
                self.text(NOTHING_PICKED),
                TextStyle::Caption,
                rect(left, top + 4.0, 300.0, 20.0),
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        let scale = context.dpi_scale();
        for (index, name) in self.picker.recent.clone().iter().enumerate() {
            let cell = rect(
                left + (index % 8) as f32 * PITCH,
                top + 4.0 + (index / 8) as f32 * PITCH,
                CELL,
                CELL,
            );
            self.cell(context, palette, cell, false, PickerHit::Recent(index))?;
            let key = picture_request(name, PictureFit::Contain, (CELL, CELL), scale).key;
            context.draw_image(key, cell, 1.0)?;
        }
        Ok(())
    }
}
