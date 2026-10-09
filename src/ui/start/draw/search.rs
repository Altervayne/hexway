//! The search row: the glyph (a magnifier, or the console's prompt), the query
//! or its placeholder, the selection behind selected text, the "Esc" keycap
//! while results show, and the divider under it. The caret is a layer; its
//! place is measured here.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_keycap;
use crate::ui::copy::KEY_ESCAPE;
use crate::ui::glyphs::glyph_set;
use crate::ui::start::Start;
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
        let width = self.size.width;
        let middle = SEARCH_HEIGHT / 2.0;
        let glyph_box = LogicalRect {
            left: SIDE_INSET,
            top: middle - GLYPH_SIZE / 2.0,
            right: SIDE_INSET + GLYPH_SIZE,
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
                width - SIDE_INSET,
                middle,
                true,
            )?;
            keycap.left - 12.0
        } else {
            width - SIDE_INSET
        };
        let row = LogicalRect {
            left: QUERY_LEFT,
            top: 0.0,
            right: right_slot,
            bottom: SEARCH_HEIGHT,
        };
        let query = self.query.text().to_owned();
        if query.is_empty() {
            let after_caret = LogicalRect {
                left: QUERY_LEFT + caret_width(self.style) + CARET_GAP * 2.0,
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
            if self.query.all_selected() {
                let selected_width = context.measure_text(&query, TextStyle::Search).width;
                context.fill_rect(
                    LogicalRect {
                        left: QUERY_LEFT,
                        top: middle - 12.0,
                        right: (QUERY_LEFT + selected_width).min(right_slot),
                        bottom: middle + 12.0,
                    },
                    palette.text_selection,
                )?;
            }
            context.draw_text(
                &query,
                TextStyle::Search,
                row,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
        }

        let before = context
            .measure_text(self.query.before_caret(), TextStyle::Search)
            .width;
        let caret_left =
            (QUERY_LEFT + before + CARET_GAP).min(right_slot - caret_width(self.style));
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

        let pixel = scale.device_pixel();
        context.fill_rect(
            LogicalRect {
                left: 0.0,
                top: SEARCH_HEIGHT,
                right: width,
                bottom: SEARCH_HEIGHT + pixel,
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
