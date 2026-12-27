//! Drawing a search result: the row it leads to by its label and its place,
//! under it what the row is for, or what it takes to show it, and a chevron.
//! A row of a module not added draws dimmed, and leads to the module's card.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::not_added;
use crate::ui::glyphs::glyph_edit;
use crate::ui::settings::page_words::{row_help, row_label};
use crate::ui::settings::row_rule::revealer;
use crate::ui::settings::search::SearchHit;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};

impl SettingsView {
    /// Result `index`, `hit`, in `bounds`.
    pub(super) fn draw_result(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (index, hit): (usize, &SearchHit),
    ) -> Result<(), RenderError> {
        let target = Target::Result(index);
        if self.hover == Some(target) || self.shows_focus(target) {
            let plate = LogicalRect {
                left: bounds.left + 4.0,
                top: bounds.top + 4.0,
                right: bounds.right - 4.0,
                bottom: bounds.bottom - 4.0,
            };
            context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.surface_control))?;
        }
        let label = LogicalRect {
            left: bounds.left + 16.0,
            top: bounds.top + 8.0,
            right: bounds.right - 40.0,
            bottom: bounds.top + 28.0,
        };
        let catalog = self.catalog;
        let missing = self.model.modules.missing(hit.page);
        let path = catalog.fill(copy::RESULT_PATH, [catalog.text(hit.page.name()), catalog.text(hit.spec.group)]);
        let label_text = row_label(&hit.spec, catalog).unwrap_or_default();
        let ink = if missing.is_some() { palette.text_tertiary } else { palette.text_primary };
        self.draw_matched_label(context, palette, label, (&label_text, ink), hit.matched, &path)?;
        let mut help = LogicalRect { top: bounds.top + 30.0, bottom: bounds.top + 46.0, ..label };
        // A row revealed in place says what reveals it.
        let revealed = revealer(&self.model, self.selected_screen(), hit.spec.id).and_then(|by| by.condition);
        if let Some(module) = missing {
            self.draw_missing_result(context, palette, &not_added(module).render(catalog), help)?;
        } else {
            let words = match revealed {
                Some(condition) => {
                    self.draw_reason_mark(context, palette, help)?;
                    help.left += 20.0;
                    condition.render(catalog)
                }
                None => row_help(&hit.spec, catalog).unwrap_or_default(),
            };
            context.draw_text(&words, TextStyle::Caption, help, palette.text_secondary, TextAlignment::Leading)?;
        }
        let center = (bounds.top + bounds.bottom) / 2.0;
        let chevron = LogicalRect {
            left: bounds.right - 28.0,
            top: center - 6.0,
            right: bounds.right - 16.0,
            bottom: center + 6.0,
        };
        context.stroke_glyph(&glyph_edit::CHEVRON_RIGHT, chevron, palette.text_secondary, GlyphFinish::Round)?;
        self.hits.push((bounds, target));
        Ok(())
    }
}
