//! Drawing "On the bar": the main screen's end modules in the order its bar
//! draws them, shown ones first, each with its checkbox, its name, and Move
//! up and Move down, which only a shown module between two shown ones
//! offers both of. The date draws inside the clock, so while the clock shows
//! the date moves with it and offers no move of its own.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::rows::RowId;
use super::draw::line_target;
use super::module_name;
use crate::config::BarModule;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{CHECKBOX_SIDE, draw_checkbox};

impl SettingsView {
    pub(super) fn draw_on_the_bar(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let order = self.bar_order();
        for (index, (module, shown)) in order.iter().enumerate() {
            let line = Self::line_at(bounds, index);
            let passes = |other: usize| order[other].1 && Some(order[other].0) != module.drawn_with();
            let first = !(0..index).any(passes);
            let last = !(index + 1..order.len()).any(passes);
            let fixed = disabled || !shown || *module == BarModule::Media || Self::moves_with_clock(&order, *module);
            let buttons = [
                (catalog.text(copy::MOVE_UP), line_target(RowId::OnTheBar, index, 1), fixed || first),
                (catalog.text(copy::MOVE_DOWN), line_target(RowId::OnTheBar, index, 2), fixed || last),
            ];
            let words_right = self.draw_line_buttons(context, palette, line, &buttons)?;
            let middle = (line.top + line.bottom) / 2.0;
            let check = LogicalRect {
                left: line.left,
                top: middle - CHECKBOX_SIDE / 2.0,
                right: line.left + CHECKBOX_SIDE,
                bottom: middle + CHECKBOX_SIDE / 2.0,
            };
            draw_checkbox(context, palette, self.style, check, *shown, disabled)?;
            let target = line_target(RowId::OnTheBar, index, 0);
            if !disabled {
                self.hits.push((check, target));
            }
            let words = LogicalRect {
                left: check.right + 12.0,
                right: words_right,
                ..line
            };
            context.draw_text(catalog.text(module_name(*module)), TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}
