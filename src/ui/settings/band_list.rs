//! The side panel's first icon row as a list in Settings > Start: a row per
//! entry with its grip, its glyph, its name and a remove glyph, then "+ Add",
//! whose menu lists the entries the row could take. An entry is moved by
//! dragging its row (8 DIP to lift) or with Alt+Up and Alt+Down; each move,
//! removal and addition is one change, written as the whole panel. An entry
//! this build cannot read stays where it is and says so. When `config.ini`
//! sets the side panel, the list only shows it.

// -- Crate Imports --
use super::SettingsView;
use super::band_menu::chip_glyph;
use super::control_size::BAND_ROW;
use super::copy;
use super::model::BandChoice;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::row_controls::RowButton;
use super::target::Target;
use crate::config::{BandEntry, Edit, SideItem, with_first_icon_row};
use crate::locale::TemplateKey;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width, draw_corner_ticks};
use crate::ui::copy::Phrase;
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit};

/// How far a press moves before its row lifts.
pub(in crate::ui) const LIFT_DISTANCE: f32 = 8.0;
/// The "+ Add" menu's width.
pub(in crate::ui) const BAND_MENU_WIDTH: f32 = 280.0;

/// A chip's row being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct BandDrag {
    pub(in crate::ui) from: usize,
    pub(in crate::ui) pressed_y: f32,
    pub(in crate::ui) y: f32,
    pub(in crate::ui) lifted: bool,
}

/// The band with the chip at `from` moved to `to`.
pub(in crate::ui) fn moved(band: &[BandEntry], from: usize, to: usize) -> Option<Vec<BandEntry>> {
    if from >= band.len() || to >= band.len() || from == to {
        return None;
    }
    let mut band = band.to_vec();
    let entry = band.remove(from);
    band.insert(to, entry);
    Some(band)
}

/// Where a row dropped at `y` (window DIPs) lands, given the list's first
/// row's top.
pub(in crate::ui) fn drop_index(top: f32, y: f32, count: usize) -> usize {
    let row = ((y - top) / BAND_ROW).floor().max(0.0) as usize;
    row.min(count.saturating_sub(1))
}

impl SettingsView {
    /// The band as entries.
    pub(in crate::ui) fn band_entries(&self) -> Vec<BandEntry> {
        self.model
            .band
            .iter()
            .map(|choice| choice.entry.clone())
            .collect()
    }

    /// The edit putting `band` as the first icon row of the side panel
    /// `items`, and its step: `step` said of `chip`. None for a row longer
    /// than an edit makes one.
    pub(in crate::ui) fn band_edit(
        items: &[SideItem],
        band: Vec<BandEntry>,
        step: TemplateKey<1>,
        chip: Option<&BandChoice>,
    ) -> (Vec<Edit>, Phrase) {
        let phrase = Phrase::new(step);
        let phrase = match chip {
            Some(chip) => chip.named_in(phrase),
            None => phrase.with("chip", String::new()),
        };
        let edits = with_first_icon_row(items, band).map(Edit::SideItems).into_iter().collect();
        (edits, phrase)
    }

    /// Draw the list in `bounds`.
    pub(in crate::ui) fn draw_band_list(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        locked: bool,
    ) -> Result<(), RenderError> {
        let band = self.model.band.clone();
        let drag = self.band_drag.filter(|drag| drag.lifted);
        for index in 0..band.len() {
            let top = bounds.top + index as f32 * BAND_ROW;
            let row = LogicalRect {
                top,
                bottom: top + BAND_ROW,
                ..bounds
            };
            let lifted = drag.is_some_and(|drag| drag.from == index);
            if !lifted {
                self.draw_band_row(context, palette, row, index, locked)?;
            }
        }
        if let Some(drag) = drag {
            let landing = drop_index(bounds.top, drag.y, band.len());
            let line_y = bounds.top
                + landing as f32 * BAND_ROW
                + if landing > drag.from { BAND_ROW } else { 0.0 };
            let line = LogicalRect {
                left: bounds.left + 8.0,
                top: line_y - 1.0,
                right: bounds.right - 8.0,
                bottom: line_y + 1.0,
            };
            context.fill_rect(line, palette.accent)?;
            let top = drag.y - BAND_ROW / 2.0;
            let row = LogicalRect {
                top,
                bottom: top + BAND_ROW,
                ..bounds
            };
            context.fill_shape(&self.plate(row, 6.0), Fill::Solid(palette.surface_control))?;
            draw_corner_ticks(context, palette, row)?;
            self.draw_band_row(context, palette, row, drag.from, true)?;
        }
        let add_top = bounds.top + band.len() as f32 * BAND_ROW + 8.0;
        let add_label = self.catalog.text(copy::ADD_TO_BAND);
        let add_width = button_width(context, add_label, false);
        let add = LogicalRect {
            left: bounds.left,
            top: add_top,
            right: bounds.left + add_width,
            bottom: add_top + BUTTON_HEIGHT,
        };
        let button = RowButton {
            label: add_label,
            target: Target::BandAdd,
            kind: ButtonKind::Plain,
            disabled: locked,
        };
        self.draw_row_button(context, palette, add, button)?;
        if self.band_menu && !locked {
            self.draw_band_menu(context, palette, add)?;
        }
        Ok(())
    }

    /// One chip's row: grip, glyph, name, and its remove glyph.
    fn draw_band_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        index: usize,
        quiet: bool,
    ) -> Result<(), RenderError> {
        let Some(choice) = self.model.band.get(index).cloned() else {
            return Ok(());
        };
        let target = Target::BandRow(index);
        let hovered = self.hover == Some(target) && !quiet;
        if hovered {
            context.fill_shape(&self.plate(row, 6.0), Fill::Solid(palette.surface_control))?;
        }
        let center = (row.top + row.bottom) / 2.0;
        let grip_ink = if hovered {
            palette.text_secondary
        } else {
            palette.text_tertiary
        };
        if !self.band_locked() {
            for (column, line) in [
                (0.0, -4.0),
                (4.0, -4.0),
                (0.0, 0.0),
                (4.0, 0.0),
                (0.0, 4.0),
                (4.0, 4.0),
            ] {
                let dot = LogicalRect {
                    left: row.left + 12.0 + column,
                    top: center + line - 1.0,
                    right: row.left + 14.0 + column,
                    bottom: center + line + 1.0,
                };
                context.fill_rect(dot, grip_ink)?;
            }
        }
        let readable = choice.item.is_some();
        let ink = if self.band_locked() || !readable {
            palette.text_disabled
        } else {
            palette.text_primary
        };
        let glyph = LogicalRect {
            left: row.left + 32.0,
            top: center - 10.0,
            right: row.left + 52.0,
            bottom: center + 10.0,
        };
        draw_listed_glyph(context, chip_glyph(&choice), glyph, ink, self.finish())?;
        let label = if readable {
            choice.label.clone()
        } else {
            self.catalog
                .fill(copy::BAND_CHIP_UNAVAILABLE, [&choice.label])
        };
        let label_box = LogicalRect {
            left: row.left + 60.0,
            right: row.right - 36.0,
            ..row
        };
        context.draw_text(
            &label,
            TextStyle::Body,
            label_box,
            ink,
            TextAlignment::Leading,
        )?;
        if self.shows_focus(target) {
            crate::ui::controls::draw_focus_ring(context, palette, self.style, row, 6.0)?;
        }
        if self.band_locked() || quiet {
            return Ok(());
        }
        let remove = LogicalRect {
            left: row.right - 30.0,
            top: center - 10.0,
            right: row.right - 10.0,
            bottom: center + 10.0,
        };
        let remove_target = Target::BandRemove(index);
        if self.hover == Some(remove_target) {
            context.fill_shape(&self.plate(remove, 4.0), Fill::Solid(palette.plate_hover))?;
        }
        let cross = LogicalRect {
            left: remove.left + 5.0,
            top: remove.top + 5.0,
            right: remove.right - 5.0,
            bottom: remove.bottom - 5.0,
        };
        context.stroke_glyph(
            &glyph_edit::CLOSE,
            cross,
            palette.text_secondary,
            GlyphFinish::Round,
        )?;
        self.hits.push((remove, remove_target));
        self.hits.push((row, target));
        Ok(())
    }

    /// Whether `config.ini` sets the band.
    pub(in crate::ui) fn band_locked(&self) -> bool {
        self.model
            .settings
            .is_locked(crate::config::SettingKey::StartSideItems)
    }
}

impl SettingsView {
    /// Take the band's chip at `index` off, said with its Undo.
    pub(in crate::ui) fn remove_band_chip(&mut self, index: usize) -> SettingsOutcome {
        let mut band = self.band_entries();
        if index >= band.len() || self.band_locked() {
            return SettingsOutcome::unchanged();
        }
        band.remove(index);
        let chip = self.model.band.get(index).cloned();
        self.focus = None;
        let items = &self.model.settings.start_side_items;
        let (edits, label) = Self::band_edit(items, band, copy::STEP_BAND_REMOVED, chip.as_ref());
        SettingsOutcome::action(SettingsAction::Commit {
            label,
            edits,
            coalesce: None,
            announce: true,
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BandEntry, BarStyle, reload_config_file};
    use crate::locale::Catalog;
    use crate::ui::settings::SettingsView;
    use crate::ui::settings::model::{BandChoice, SettingsModel};
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::test_model::{model, model_with};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
    use std::time::Instant;

    fn chip(token: &str, copy_label: Option<&'static str>) -> BandChoice {
        let copy_label = copy_label.and(crate::ui::copy::builtin_name(token));
        BandChoice {
            entry: BandEntry::Builtin(token.to_owned()),
            label: token.to_owned(),
            copy_label,
            item: None,
        }
    }

    fn with_band(mut model: SettingsModel) -> SettingsModel {
        model.band = vec![chip("lock", Some("Lock")), chip("snip", Some("Snip"))];
        model
    }

    #[test]
    fn a_band_config_ini_sets_is_neither_removed_nor_moved() {
        let config = reload_config_file(Some(b"[start]\nband = builtin:lock, builtin:snip\n"))
            .expect("the file reads");
        let mut view = SettingsView::new(
            with_band(model_with(&config)),
            BarStyle::Premium,
            Catalog::english(),
        );
        let now = Instant::now();
        assert_eq!(
            view.activate(Target::BandRemove(0), now).action,
            SettingsAction::None
        );
        view.focus = Some(Target::BandRow(0));
        let alt_down = StartKeyEvent::Pressed {
            key: StartKey::Down,
            modifiers: StartModifiers {
                alt: true,
                ..StartModifiers::default()
            },
            repeat: false,
        };
        assert!(!matches!(
            view.on_key(alt_down, now).action,
            SettingsAction::Commit { .. }
        ));
    }

    #[test]
    fn a_chip_is_never_added_to_a_band_config_ini_sets() {
        let config =
            reload_config_file(Some(b"[start]\nband = builtin:lock\n")).expect("the file reads");
        let mut model = with_band(model_with(&config));
        model.band_choices = vec![chip("show_desktop", Some("Show desktop"))];
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let outcome = view.activate(Target::BandChoice(0), Instant::now());
        assert_eq!(outcome.action, SettingsAction::None);
    }

    #[test]
    fn a_removed_built_in_chip_is_named_by_its_copy() {
        let mut view = SettingsView::new(with_band(model()), BarStyle::Premium, Catalog::english());
        let outcome = view.activate(Target::BandRemove(1), Instant::now());
        let SettingsAction::Commit {
            label, announce, ..
        } = outcome.action
        else {
            panic!("a commit");
        };
        assert!(announce);
        assert_eq!(
            label.render(Catalog::english()),
            "Removed Snip from the side panel"
        );
    }
}
