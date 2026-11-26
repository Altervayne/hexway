//! The side panel list's "+ Add" menu, Start's own rows with "App or file..."
//! for its app and file rows: an app or file and a folder, each put on the
//! panel through a quick command made for it; Places, Tools, Quick command
//! and Routine, each opening a cascade beside the menu of what the panel
//! does not hold (a quick command or routine cascade ends with a new one);
//! then an icon row and a divider. A cascade with nothing to offer shows
//! off and opens nothing.

// -- Crate Imports --
use super::SettingsView;
use super::band_list::BAND_MENU_WIDTH;
use super::band_tools::EmptyItem;
use super::control_size::MENU_ROW;
use super::copy;
use super::band_model::{BandCascade, BandChoice};
use super::model::SettingsModel;
use super::target::Target;
use crate::config::TileTarget;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit, glyph_set, glyph_tools, place_glyphs, side_glyphs};
use crate::ui::start::{PathKind, SideTarget, action_glyph};

/// The rule between the menu's groups of rows.
const RULE_GAP: f32 = 9.0;
/// The cascades, in the menu's order, after its two path rows and a rule.
const CASCADES: [(BandCascade, TextKey); 4] = [
    (BandCascade::Places, copy::BAND_PLACES),
    (BandCascade::Tools, copy::BAND_TOOLS),
    (BandCascade::QuickCommands, copy::BAND_QUICK_COMMAND),
    (BandCascade::Routines, copy::BAND_ROUTINE),
];
/// The menu's rows: two path rows, four cascades, an icon row and a divider.
const MENU_ROWS: f32 = 8.0;
/// A cascade's first row's offset from the menu's top.
const CASCADES_TOP: f32 = 2.0 * MENU_ROW + RULE_GAP;

/// The menu's height.
fn top_menu_height() -> f32 {
    MENU_ROWS * MENU_ROW + 2.0 * RULE_GAP
}

/// The entries `cascade` offers, by their place among the model's.
pub(in crate::ui) fn offered(model: &SettingsModel, cascade: BandCascade) -> Vec<(usize, &BandChoice)> {
    let offers = model.band_choices.iter().enumerate();
    offers.filter(|(_, offer)| offer.cascade == cascade).map(|(index, offer)| (index, &offer.choice)).collect()
}

/// Whether `cascade` ends with a new quick command or routine.
fn makes_new(cascade: BandCascade) -> bool {
    matches!(cascade, BandCascade::QuickCommands | BandCascade::Routines)
}

/// How tall `cascade` is, or `None` when it offers nothing.
pub(in crate::ui) fn cascade_height(model: &SettingsModel, cascade: BandCascade) -> Option<f32> {
    let rows = offered(model, cascade).len();
    let height = rows as f32 * MENU_ROW;
    match (rows, makes_new(cascade)) {
        (0, false) => None,
        (0, true) => Some(MENU_ROW),
        (_, true) => Some(height + RULE_GAP + MENU_ROW),
        (_, false) => Some(height),
    }
}

/// Where a menu row's glyph sits.
fn menu_glyph_box(row: LogicalRect) -> LogicalRect {
    let center = (row.top + row.bottom) / 2.0;
    LogicalRect {
        left: row.left + 12.0,
        top: center - 8.0,
        right: row.left + 28.0,
        bottom: center + 8.0,
    }
}

/// The room the open menu takes under its button: the menu, or a cascade
/// reaching below it. It keeps the room of its tallest cascade, so opening
/// one never moves the page.
pub(in crate::ui) fn band_menu_height(model: &SettingsModel) -> f32 {
    CASCADES.iter().enumerate().fold(top_menu_height(), |tallest, (place, (cascade, _))| {
        let top = CASCADES_TOP + place as f32 * MENU_ROW;
        cascade_height(model, *cascade).map_or(tallest, |height| tallest.max(top + height))
    })
}

impl SettingsView {
    /// The "+ Add" menu under `button`, and the cascade open beside it.
    pub(in crate::ui) fn draw_band_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        button: LogicalRect,
    ) -> Result<(), RenderError> {
        let menu = LogicalRect {
            left: button.left,
            top: button.bottom + 4.0,
            right: button.left + BAND_MENU_WIDTH,
            bottom: button.bottom + 4.0 + top_menu_height(),
        };
        context.fill_shape(&self.plate(menu, 8.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(menu, 8.0), palette.stroke_subtle)?;
        let row_at = |top: f32| LogicalRect {
            top,
            bottom: top + MENU_ROW,
            ..menu
        };
        let paths = [
            (PathKind::File, copy::ADD_APP_OR_FILE, &glyph_set::PAGE),
            (PathKind::Folder, copy::ADD_FOLDER, &glyph_edit::FOLDER),
        ];
        for (place, (kind, label, glyph)) in paths.into_iter().enumerate() {
            let label = self.catalog.text(label);
            self.draw_menu_row(context, palette, row_at(menu.top + place as f32 * MENU_ROW), (glyph, label), Target::BandPath(kind))?;
        }
        self.draw_menu_rule(context, palette, menu, menu.top + 2.0 * MENU_ROW)?;
        for (place, (cascade, label)) in CASCADES.into_iter().enumerate() {
            let row = row_at(menu.top + CASCADES_TOP + place as f32 * MENU_ROW);
            let glyph = match cascade {
                BandCascade::Places => &place_glyphs::THIS_PC,
                BandCascade::Tools => &glyph_tools::SLIDERS,
                BandCascade::QuickCommands => &glyph_set::BOLT,
                BandCascade::Routines => &glyph_set::SEQUENCE,
            };
            let label = self.catalog.text(label);
            let off = cascade_height(&self.model, cascade).is_none();
            self.draw_cascade_row(context, palette, row, (glyph, label), cascade, off)?;
        }
        let empties_top = menu.top + CASCADES_TOP + 4.0 * MENU_ROW;
        self.draw_menu_rule(context, palette, menu, empties_top)?;
        let empties = [
            (EmptyItem::IconRow, copy::BAND_ICON_ROW, &side_glyphs::ICON_ROW),
            (EmptyItem::Divider, copy::BAND_DIVIDER, &side_glyphs::DIVIDER),
        ];
        for (place, (item, label, glyph)) in empties.into_iter().enumerate() {
            let row = row_at(empties_top + RULE_GAP + place as f32 * MENU_ROW);
            let label = self.catalog.text(label);
            self.draw_menu_row(context, palette, row, (glyph, label), Target::BandInsert(item))?;
        }
        match self.band.cascade {
            Some(cascade) => self.draw_band_cascade(context, palette, menu, cascade),
            None => Ok(()),
        }
    }

    /// The open `cascade`, beside `menu` from its row's top.
    fn draw_band_cascade(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        menu: LogicalRect,
        cascade: BandCascade,
    ) -> Result<(), RenderError> {
        let Some(height) = cascade_height(&self.model, cascade) else {
            return Ok(());
        };
        let place = CASCADES.iter().position(|(open, _)| *open == cascade).unwrap_or(0);
        let top = menu.top + CASCADES_TOP + place as f32 * MENU_ROW;
        let plate = LogicalRect {
            left: menu.right + 4.0,
            top,
            right: menu.right + 4.0 + BAND_MENU_WIDTH,
            bottom: top + height,
        };
        context.fill_shape(&self.plate(plate, 8.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(plate, 8.0), palette.stroke_subtle)?;
        let rows: Vec<(usize, BandChoice)> =
            offered(&self.model, cascade).into_iter().map(|(index, choice)| (index, choice.clone())).collect();
        for (place, (index, choice)) in rows.iter().enumerate() {
            let row = LogicalRect { top: top + place as f32 * MENU_ROW, bottom: top + (place + 1) as f32 * MENU_ROW, ..plate };
            self.draw_menu_row(context, palette, row, (chip_glyph(choice), &choice.label), Target::BandChoice(*index))?;
        }
        if !makes_new(cascade) {
            return Ok(());
        }
        let mut new_top = top + rows.len() as f32 * MENU_ROW;
        if !rows.is_empty() {
            self.draw_menu_rule(context, palette, plate, new_top)?;
            new_top += RULE_GAP;
        }
        let label = match cascade {
            BandCascade::Routines => self.catalog.text(copy::BAND_NEW_ROUTINE),
            _ => self.catalog.text(copy::BAND_NEW_QUICK_COMMAND),
        };
        let row = LogicalRect { top: new_top, bottom: new_top + MENU_ROW, ..plate };
        self.draw_menu_row(context, palette, row, (&glyph_edit::PLUS, label), Target::BandNew(cascade))
    }

    /// A rule across `menu` in the gap from `top`.
    fn draw_menu_rule(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        menu: LogicalRect,
        top: f32,
    ) -> Result<(), RenderError> {
        let rule_y = top + RULE_GAP / 2.0;
        let pixel = context.dpi_scale().device_pixel();
        let rule = LogicalRect {
            left: menu.left + 12.0,
            top: rule_y,
            right: menu.right - 12.0,
            bottom: rule_y + pixel,
        };
        context.fill_rect(rule, palette.stroke_subtle)
    }

    /// A row that opens `cascade`: its chevron, lit while it is open, or off
    /// when it offers nothing.
    fn draw_cascade_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        face: (&'static Glyph, &str),
        cascade: BandCascade,
        off: bool,
    ) -> Result<(), RenderError> {
        let target = Target::BandCascade(cascade);
        if self.band.cascade == Some(cascade) {
            let plate = LogicalRect { left: row.left + 4.0, top: row.top + 2.0, right: row.right - 4.0, bottom: row.bottom - 2.0 };
            context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.plate_hover))?;
        }
        match off {
            true => {
                let glyph_box = menu_glyph_box(row);
                draw_listed_glyph(context, face.0, glyph_box, palette.text_disabled, &palette.logo, self.finish())?;
                let label_box = LogicalRect { left: row.left + 36.0, ..row };
                context.draw_text(face.1, TextStyle::Body, label_box, palette.text_disabled, TextAlignment::Leading)?;
            }
            false => self.draw_menu_row(context, palette, row, face, target)?,
        }
        let center = (row.top + row.bottom) / 2.0;
        let chevron = LogicalRect { left: row.right - 20.0, top: center - 5.0, right: row.right - 10.0, bottom: center + 5.0 };
        let ink = if off { palette.text_disabled } else { palette.text_secondary };
        context.stroke_glyph(&glyph_edit::CHEVRON_RIGHT, chevron, ink, self.finish())
    }

    /// One row of the menu: its hover plate, glyph and label.
    fn draw_menu_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        (glyph, label): (&'static Glyph, &str),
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
        draw_listed_glyph(context, glyph, menu_glyph_box(row), palette.text_secondary, &palette.logo, self.finish())?;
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

