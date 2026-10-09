//! The band list's "+ Add" menu: a row per chip the band could take, each
//! with its glyph, or a line saying every chip is already on the band.

// -- Crate Imports --
use super::SettingsView;
use super::band_list::BAND_MENU_WIDTH;
use super::control_size::MENU_ROW;
use super::copy;
use super::model::BandChoice;
use super::target::Target;
use crate::config::TileTarget;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{glyph_edit, glyph_set};
use crate::ui::start::{BandItem, action_glyph};

impl SettingsView {
    /// The "+ Add" menu under `button`: a row per chip the band could take.
    pub(in crate::ui) fn draw_band_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        button: LogicalRect,
    ) -> Result<(), RenderError> {
        let choices = self.model.band_choices.clone();
        let rows = choices.len().max(1) as f32;
        let menu = LogicalRect {
            left: button.left,
            top: button.bottom + 4.0,
            right: button.left + BAND_MENU_WIDTH,
            bottom: button.bottom + 4.0 + rows * MENU_ROW,
        };
        context.fill_shape(&self.plate(menu, 8.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(menu, 8.0), palette.stroke_subtle)?;
        if choices.is_empty() {
            let line = LogicalRect {
                left: menu.left + 12.0,
                ..menu
            };
            return context.draw_text(
                self.catalog.text(copy::BAND_HAS_EVERY_CHIP),
                TextStyle::Caption,
                line,
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        for (index, choice) in choices.iter().enumerate() {
            let top = menu.top + index as f32 * MENU_ROW;
            let row = LogicalRect {
                top,
                bottom: top + MENU_ROW,
                ..menu
            };
            let target = Target::BandChoice(index);
            if self.hover == Some(target) || self.shows_focus(target) {
                let plate = LogicalRect {
                    left: row.left + 4.0,
                    top: row.top + 2.0,
                    right: row.right - 4.0,
                    bottom: row.bottom - 2.0,
                };
                context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            let center = (row.top + row.bottom) / 2.0;
            let glyph = LogicalRect {
                left: row.left + 12.0,
                top: center - 8.0,
                right: row.left + 28.0,
                bottom: center + 8.0,
            };
            context.stroke_glyph(
                chip_glyph(choice),
                glyph,
                palette.text_secondary,
                self.finish(),
            )?;
            let label = LogicalRect {
                left: row.left + 36.0,
                ..row
            };
            context.draw_text(
                &choice.label,
                TextStyle::Body,
                label,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            self.hits.push((row, target));
        }
        Ok(())
    }
}

/// The glyph a chip shows.
pub(in crate::ui) fn chip_glyph(choice: &BandChoice) -> &'static Glyph {
    match &choice.item {
        Some(BandItem::Action { action, .. }) => action_glyph(*action),
        Some(BandItem::Command(TileTarget::Routine(_))) => &glyph_set::SEQUENCE,
        Some(BandItem::Command(_)) => &glyph_set::BOLT,
        None => &glyph_edit::CLOSE,
    }
}
