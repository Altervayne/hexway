//! The band list's "+ Add" menu: an app or file and a folder, each put on the
//! band through a quick command made for it, then a row per chip the band
//! could take, each with its glyph, or a line saying every chip is already on
//! the band.

// -- Crate Imports --
use super::SettingsView;
use super::band_list::BAND_MENU_WIDTH;
use super::control_size::MENU_ROW;
use super::copy;
use super::model::{BandChoice, SettingsModel};
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::config::TileTarget;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit, glyph_set};
use crate::ui::start::{PathKind, SideTarget, action_glyph};

/// The menu's rows that pick an app, file or folder, before the chips.
const PATH_ROWS: [(PathKind, TextKey); 2] = [
    (PathKind::File, copy::ADD_APP_OR_FILE),
    (PathKind::Folder, copy::ADD_FOLDER),
];
/// The rule between the path rows and the chips.
const RULE_GAP: f32 = 9.0;

/// The menu's height: its path rows, the rule, and a row per chip it offers
/// or the line saying it offers none.
pub(in crate::ui) fn band_menu_height(model: &SettingsModel) -> f32 {
    let chips = model.band_choices.len().max(1);
    (PATH_ROWS.len() + chips) as f32 * MENU_ROW + RULE_GAP
}

impl SettingsView {
    /// The "+ Add" menu under `button`: an app or file, a folder, then a row
    /// per chip the band could take.
    pub(in crate::ui) fn draw_band_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        button: LogicalRect,
    ) -> Result<(), RenderError> {
        let choices = self.model.band_choices.clone();
        let menu = LogicalRect {
            left: button.left,
            top: button.bottom + 4.0,
            right: button.left + BAND_MENU_WIDTH,
            bottom: button.bottom + 4.0 + band_menu_height(&self.model),
        };
        context.fill_shape(&self.plate(menu, 8.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(menu, 8.0), palette.stroke_subtle)?;
        let row_at = |top: f32| LogicalRect {
            top,
            bottom: top + MENU_ROW,
            ..menu
        };
        for (index, (kind, label)) in PATH_ROWS.into_iter().enumerate() {
            let glyph = match kind {
                PathKind::File => &glyph_set::PAGE,
                PathKind::Folder => &glyph_edit::FOLDER,
            };
            let row = row_at(menu.top + index as f32 * MENU_ROW);
            let label = self.catalog.text(label).to_owned();
            self.draw_menu_row(context, palette, row, glyph, &label, Target::BandPath(kind))?;
        }
        let rule_y = menu.top + PATH_ROWS.len() as f32 * MENU_ROW + RULE_GAP / 2.0;
        let pixel = context.dpi_scale().device_pixel();
        let rule = LogicalRect {
            left: menu.left + 12.0,
            top: rule_y,
            right: menu.right - 12.0,
            bottom: rule_y + pixel,
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let chips_top = menu.top + PATH_ROWS.len() as f32 * MENU_ROW + RULE_GAP;
        if choices.is_empty() {
            let line = LogicalRect {
                left: menu.left + 12.0,
                ..row_at(chips_top)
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
            let row = row_at(chips_top + index as f32 * MENU_ROW);
            let target = Target::BandChoice(index);
            self.draw_menu_row(context, palette, row, chip_glyph(choice), &choice.label, target)?;
        }
        Ok(())
    }

    /// One row of the menu: its hover plate, glyph and label.
    fn draw_menu_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        glyph: &'static Glyph,
        label: &str,
        target: Target,
    ) -> Result<(), RenderError> {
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
        let glyph_box = LogicalRect {
            left: row.left + 12.0,
            top: center - 8.0,
            right: row.left + 28.0,
            bottom: center + 8.0,
        };
        draw_listed_glyph(context, glyph, glyph_box, palette.text_secondary, self.finish())?;
        let label_box = LogicalRect {
            left: row.left + 36.0,
            ..row
        };
        context.draw_text(
            label,
            TextStyle::Body,
            label_box,
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        self.hits.push((row, target));
        Ok(())
    }
}

/// The glyph a chip shows.
pub(in crate::ui) fn chip_glyph(choice: &BandChoice) -> &'static Glyph {
    match &choice.item {
        Some(SideTarget::Action { action, .. }) => action_glyph(*action),
        Some(SideTarget::Command(TileTarget::Routine(_))) => &glyph_set::SEQUENCE,
        Some(SideTarget::Command(_)) => &glyph_set::BOLT,
        None => &glyph_edit::CLOSE,
    }
}

impl SettingsView {
    /// Put the menu's choice at `index` on the band, as one step.
    pub(in crate::ui) fn add_band_chip(&mut self, index: usize) -> SettingsOutcome {
        let Some(choice) = self.model.band_choices.get(index).cloned() else {
            return SettingsOutcome::unchanged();
        };
        if self.band_locked() {
            return SettingsOutcome::unchanged();
        }
        self.band_menu = false;
        let mut band = self.band_entries();
        band.push(choice.entry.clone());
        self.commit_edits(
            Self::band_edit(&self.model.settings.start_side_items, band, copy::STEP_BAND_ADDED, Some(&choice)),
            None,
        )
    }
}
