//! The search row, across the grid column: the glyph (a magnifier, or the
//! console's prompt), the query or its placeholder, the selection behind
//! selected text, the "Esc" keycap while results show, and the divider under
//! it. The caret is a layer; its
//! place is measured here, and where the query's characters fell is kept for
//! the pointer.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{FieldLayout, draw_keycap, slid};
use crate::ui::copy::KEY_ESCAPE;
use crate::ui::glyphs::glyph_set;
use crate::ui::start::{Start, Target};
use crate::ui::start::geometry::{SEARCH_HEIGHT, SIDE_INSET};
use crate::ui::start::start_copy::SEARCH_PLACEHOLDER;

const GLYPH_SIZE: f32 = 20.0;
const QUERY_LEFT: f32 = 48.0;
const CARET_GAP: f32 = 1.0;

impl Start {
    pub(super) fn draw_search_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let column = self.geometry().column;
        let query_left = column.left + QUERY_LEFT;
        let middle = SEARCH_HEIGHT / 2.0;
        let glyph_box = LogicalRect {
            left: column.left + SIDE_INSET,
            top: middle - GLYPH_SIZE / 2.0,
            right: column.left + SIDE_INSET + GLYPH_SIZE,
            bottom: middle + GLYPH_SIZE / 2.0,
        };
        match self.style {
            BarStyle::Premium => context.stroke_glyph(
                &glyph_set::SEARCH,
                glyph_box,
                palette.text_secondary,
                GlyphFinish::Round,
            )?,
            BarStyle::Console => context.stroke_glyph(
                &glyph_set::PROMPT,
                glyph_box,
                palette.accent,
                GlyphFinish::Square,
            )?,
        }

        let right_slot = if self.in_results() {
            let keycap = draw_keycap(
                context,
                palette,
                self.style,
                self.text(KEY_ESCAPE),
                column.right - SIDE_INSET,
                middle,
                true,
            )?;
            keycap.left - 12.0
        } else {
            column.right - SIDE_INSET
        };
        let row = LogicalRect {
            left: query_left,
            top: 0.0,
            right: right_slot,
            bottom: SEARCH_HEIGHT,
        };
        let query = self.query.text().to_owned();
        let stops = context.caret_stops(&query, TextStyle::Search);
        // The query slides only as far as keeps the caret in view, never
        // cut short with an ellipsis.
        let text_width = stops.last().copied().unwrap_or_default();
        let room = row.width() - caret_width(self.style) - CARET_GAP;
        let kept = self.fields.query.as_ref().map_or(0.0, FieldLayout::shift);
        let caret_at = stops.get(self.query.caret()).copied().unwrap_or(text_width);
        let shift = slid(kept, caret_at, text_width, room);
        let layout = FieldLayout::new(row, query_left - shift, &stops);
        if query.is_empty() {
            let after_caret = LogicalRect {
                left: query_left + caret_width(self.style) + CARET_GAP * 2.0,
                ..row
            };
            context.draw_text(
                self.text(SEARCH_PLACEHOLDER),
                TextStyle::Search,
                after_caret,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        } else {
            let laid = LogicalRect {
                left: query_left - shift,
                right: query_left - shift + text_width.ceil() + 2.0,
                ..row
            };
            let selection = self.query.selection();
            context.with_clip(row, |context| {
                if let Some((start, end)) = selection {
                    let selected = LogicalRect {
                        left: layout.stop(start),
                        top: middle - 12.0,
                        right: layout.stop(end),
                        bottom: middle + 12.0,
                    };
                    context.fill_rect(selected, palette.text_selection)?;
                }
                context.draw_text(&query, TextStyle::Search, laid, palette.text_primary, TextAlignment::Leading)
            })?;
            self.hits.push((row, Target::Query));
        }
        let caret_left = (layout.stop(self.query.caret()) + CARET_GAP).min(right_slot - caret_width(self.style));
        self.fields.query = Some(layout);
        let caret_height = match self.style {
            BarStyle::Premium => 20.0,
            BarStyle::Console => 18.0,
        };
        let scale = context.dpi_scale();
        self.motion.caret_rect = Some(LogicalRect {
            left: scale.snap(caret_left),
            top: middle - caret_height / 2.0,
            right: scale.snap(caret_left) + caret_width(self.style),
            bottom: middle + caret_height / 2.0,
        });

        // The divider runs under the column only, meeting the panel's.
        let pixel = scale.device_pixel();
        context.fill_rect(
            LogicalRect {
                top: SEARCH_HEIGHT,
                bottom: SEARCH_HEIGHT + pixel,
                ..column
            },
            palette.stroke_subtle,
        )
    }
}

fn caret_width(style: BarStyle) -> f32 {
    match style {
        BarStyle::Premium => 2.0,
        BarStyle::Console => 8.0,
    }
}
