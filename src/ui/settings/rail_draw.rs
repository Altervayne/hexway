//! The page rail: the search field at its top, then a plate per page with
//! its glyph and name, About at the foot. The page shown takes the accent
//! wash and a short accent rail; while a search runs, no page is.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::geometry::SEARCH_FIELD;
use super::pages::Page;
use super::target::Target;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{FieldLook, draw_focus_ring, draw_text_field};
use crate::ui::glyphs::glyph_set;

impl SettingsView {
    /// Draw the rail in `bounds`.
    pub(in crate::ui) fn draw_rail(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        let searching = self.field.as_ref().is_some_and(|field| field.row.is_none());
        let look = FieldLook {
            text: self.search.text(),
            placeholder: self.catalog.text(copy::FIND_A_SETTING),
            editing: searching.then_some(&self.search),
            refused: false,
            disabled: false,
            lead: 22.0,
        };
        let caret = draw_text_field(context, palette, self.style, SEARCH_FIELD, &look)?;
        if searching {
            self.caret = caret;
        }
        let glyph = LogicalRect {
            left: SEARCH_FIELD.left + 10.0,
            top: SEARCH_FIELD.top + 10.0,
            right: SEARCH_FIELD.left + 26.0,
            bottom: SEARCH_FIELD.top + 26.0,
        };
        let finish = self.finish();
        context.stroke_glyph(&glyph_set::SEARCH, glyph, palette.text_secondary, finish)?;
        if self.shows_focus(Target::Search) && !searching {
            draw_focus_ring(context, palette, self.style, SEARCH_FIELD, 6.0)?;
        }
        self.hits.push((SEARCH_FIELD, Target::Search));
        let regions = self.regions();
        let in_search = !self.search.is_empty();
        for (index, page) in self.rail_pages().into_iter().enumerate() {
            let plate = regions.rail_item(index, page == Page::About);
            let target = Target::Nav(page);
            let selected = page == self.page && !in_search;
            let shape = match self.style {
                BarStyle::Premium => Shape::RoundedRect {
                    bounds: LogicalRect {
                        top: plate.top + 4.0,
                        bottom: plate.bottom - 4.0,
                        ..plate
                    },
                    radius: 6.0,
                },
                BarStyle::Console => Shape::Rect(LogicalRect {
                    top: plate.top + 4.0,
                    bottom: plate.bottom - 4.0,
                    ..plate
                }),
            };
            if selected {
                context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
                let center = (plate.top + plate.bottom) / 2.0;
                context.fill_rect(
                    LogicalRect {
                        left: plate.left + 6.0,
                        top: center - 8.0,
                        right: plate.left + 9.0,
                        bottom: center + 8.0,
                    },
                    palette.accent,
                )?;
            } else if self.hover == Some(target) {
                context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
            }
            let ink = if selected || self.hover == Some(target) {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            let center = (plate.top + plate.bottom) / 2.0;
            let glyph_box = LogicalRect {
                left: plate.left + 16.0,
                top: center - 10.0,
                right: plate.left + 36.0,
                bottom: center + 10.0,
            };
            context.stroke_glyph(page.glyph(), glyph_box, ink, finish)?;
            let label = LogicalRect {
                left: plate.left + 48.0,
                ..plate
            };
            context.draw_text(
                self.catalog.text(page.name()),
                TextStyle::Body,
                label,
                ink,
                TextAlignment::Leading,
            )?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, shape.bounds(), 6.0)?;
            }
            self.hits.push((plate, target));
        }
        Ok(())
    }

    /// The glyph finish this style draws with.
    pub(in crate::ui) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }
}
