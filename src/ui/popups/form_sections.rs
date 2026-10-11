//! The capture panel's other screens: their windows sit under one row,
//! "Other screens (2)", folded and unticked unless a window there was the
//! one right-clicked. Opening the row puts their rows back after it, ticks
//! as they were; folding it keeps them aside, so nothing ticked is lost.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::locale::PluralKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::{glyph_edit, glyph_tools};

/// The row's words. Its count: the windows on other screens.
const OTHER_SCREENS: PluralKey<0> = PluralKey::new("hive.capture.other_screens", []);

impl WindowFlyout {
    /// Open or fold the section at `index`. Returns whether it changed.
    pub(super) fn toggle_section(&mut self, index: usize) -> bool {
        let Some(FlyoutRow::Section { open, folded, .. }) = self.rows.get_mut(index) else {
            return false;
        };
        let now_open = !*open;
        *open = now_open;
        if now_open {
            let rows = std::mem::take(folded);
            self.rows.splice(index + 1..index + 1, rows);
        } else {
            let end = (index + 1..self.rows.len())
                .find(|at| !matches!(self.rows[*at], FlyoutRow::Check { .. }))
                .unwrap_or(self.rows.len());
            let rows: Vec<FlyoutRow> = self.rows.drain(index + 1..end).collect();
            if let Some(FlyoutRow::Section { folded, .. }) = self.rows.get_mut(index) {
                *folded = rows;
            }
            self.selected = self.selected.map(|selected| selected.min(index));
        }
        self.recount();
        true
    }

    /// The section row at `index` in `bounds`: a chevron, then its words.
    pub(super) fn draw_section(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (count, open): (usize, bool),
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let glyph = if open {
            &glyph_tools::CHEVRON_DOWN
        } else {
            &glyph_edit::CHEVRON_RIGHT
        };
        let glyph_box = LogicalRect {
            left: bounds.left + 12.0,
            top: middle - 6.0,
            right: bounds.left + 24.0,
            bottom: middle + 6.0,
        };
        context.stroke_glyph(glyph, glyph_box, palette.text_secondary, GlyphFinish::Round)?;
        let words = LogicalRect {
            left: bounds.left + 32.0,
            ..bounds
        };
        context.draw_text(
            &self.catalog.count(OTHER_SCREENS, count, []),
            TextStyle::Caption,
            words,
            palette.text_secondary,
            TextAlignment::Leading,
        )
    }
}
