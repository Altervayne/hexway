//! The info button after the remove-settings row's label, and the sheet it
//! opens under the row: a recessed well with its title and, in plain words,
//! what goes to the Recycle Bin and what never does, the first paragraph led
//! in bold.

// -- Crate Imports --
use super::InstallerView;
use super::part_draw::{BODY_LINE, CAPTION_LINE, lines_of};
use super::target::Target;
use super::uninstall_page::sheet_paragraphs;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_settings;

/// The info button's side.
const INFO_SIDE: f32 = 24.0;
/// The sheet's inset under its row and its padding.
pub(super) const SHEET_INSET: f32 = 16.0;
pub(super) const SHEET_PADDING: f32 = 12.0;

impl InstallerView {
    /// The info button that opens the sheet, centred on `center`.
    pub(super) fn draw_info(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        center: f32,
        open: bool,
    ) -> Result<(), RenderError> {
        let cell = LogicalRect { left, top: center - INFO_SIDE / 2.0, right: left + INFO_SIDE, bottom: center + INFO_SIDE / 2.0 };
        let hovered = self.hover == Some(Target::Info);
        let (plate, ink) = match (open, hovered) {
            (true, _) => (Some(palette.accent_wash), palette.written.accent),
            (false, true) => (Some(palette.surface_control), palette.text_primary),
            (false, false) => (None, palette.text_tertiary),
        };
        if let Some(plate) = plate {
            context.fill_shape(&self.plate(cell, 6.0), Fill::Solid(plate))?;
        }
        let glyph = LogicalRect { left: left + 4.0, top: cell.top + 4.0, right: left + 20.0, bottom: cell.top + 20.0 };
        context.stroke_glyph(&glyph_settings::INFO, glyph, ink, self.finish())?;
        self.hits.push((cell, Target::Info));
        Ok(())
    }

    /// The sheet's height, under a row of a card `width` wide.
    pub(super) fn sheet_height(&self, context: &RenderContext<'_>, width: f32) -> f32 {
        let room = width - SHEET_INSET * 2.0 - SHEET_PADDING * 2.0;
        let (lead, paragraphs) = sheet_paragraphs(self.model.facts.copies_there, self.catalog);
        let first = format!("{lead} {}", paragraphs[0]);
        let texts = std::iter::once(first.as_str()).chain(paragraphs[1..].iter().map(String::as_str));
        let lines: f32 = texts.map(|text| lines_of(context, text, TextStyle::Caption, room - 12.0).len() as f32).sum();
        SHEET_PADDING * 2.0 + BODY_LINE + 8.0 + lines * CAPTION_LINE + 8.0 * 3.0
    }

    /// The sheet: a recessed well with its title and what goes, in plain
    /// words, the first paragraph led in bold.
    pub(super) fn draw_sheet(&mut self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let well = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 6.0 },
        };
        context.fill_shape(&well, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&well, palette.stroke_subtle)?;
        let left = bounds.left + SHEET_PADDING;
        let right = bounds.right - SHEET_PADDING;
        let title = LogicalRect { left, top: bounds.top + SHEET_PADDING, right, bottom: bounds.top + SHEET_PADDING + BODY_LINE };
        let words = self.catalog.text(super::copy::SHEET_TITLE);
        context.draw_text(words, TextStyle::Body, title, palette.text_primary, TextAlignment::Leading)?;
        let (lead, paragraphs) = sheet_paragraphs(self.model.facts.copies_there, self.catalog);
        let mut top = title.bottom + 8.0;
        for (index, paragraph) in paragraphs.iter().enumerate() {
            let text = if index == 0 { format!("{lead} {paragraph}") } else { paragraph.clone() };
            // Wrapped a little short: the bold lead is wider than its plain
            // measure.
            let lines = lines_of(context, &text, TextStyle::Caption, right - left - 12.0);
            for (number, line) in lines.iter().enumerate() {
                let line_top = top + number as f32 * CAPTION_LINE;
                let bounds = LogicalRect { left, top: line_top, right: right + SHEET_PADDING, bottom: line_top + CAPTION_LINE };
                let rest = match line.strip_prefix(lead.as_str()).filter(|_| index == 0 && number == 0) {
                    Some(rest) => {
                        context.draw_text(&lead, TextStyle::CaptionStrong, bounds, palette.text_primary, TextAlignment::Leading)?;
                        let lead_width = context.measure_text(&lead, TextStyle::CaptionStrong).width.ceil();
                        (rest, LogicalRect { left: left + lead_width, ..bounds })
                    }
                    None => (line.as_str(), bounds),
                };
                context.draw_text(rest.0, TextStyle::Caption, rest.1, palette.text_secondary, TextAlignment::Leading)?;
            }
            top += lines.len() as f32 * CAPTION_LINE + 8.0;
        }
        Ok(())
    }

}
