//! Drawing the content: the page (or the search's results) laid out for the
//! window's width, the open sheet with it, scrolled, and clipped to the
//! viewport, with the next stops of the focus just out of it (`beyond`), then the scroll thumb while it overflows. The layout drawn is
//! kept, so input and the keyboard read the same places. The scope band
//! draws last, over the rows it pins above.

// Submodules.
mod beyond;
mod group_draw;
mod head_draw;
mod result_draw;
mod scope_draw;

// -- Crate Imports --
use super::SettingsView;
use super::layout::{Block, LayoutInput, lay_out};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_set;
pub(in crate::ui) use beyond::Beyond;
use beyond::on_screen;
use scope_draw::ScopeBand;

/// `rect` moved down by `by`.
pub(in crate::ui) fn shifted(rect: LogicalRect, by: f32) -> LogicalRect {
    LogicalRect {
        top: rect.top + by,
        bottom: rect.bottom + by,
        ..rect
    }
}

impl SettingsView {
    /// Lay the content out again for the window as it is now.
    pub(in crate::ui) fn relayout(&mut self, context: &RenderContext<'_>) {
        self.relayout_with(&|text, style| context.measure_text(text, style).width);
    }

    /// Lay the content out with `measure`, keeping an anchored row where it
    /// showed.
    pub(in crate::ui) fn relayout_with(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        self.forget_finding_without_capture();
        let regions = self.regions();
        let query = self.search.text().to_owned();
        let input = LayoutInput {
            model: &self.model,
            page: self.page,
            search: (!query.trim().is_empty()).then_some((query.as_str(), &self.search_hits[..])),
            column_left: regions.column_left,
            column_width: regions.column_width,
            confirming: self.confirm.as_ref().map(|(row, _)| *row),
            sheet: self.sheet,
            note: self.note.as_ref().map(|(row, words)| (*row, words)),
            recording: self.capture.map(|capture| capture.row),
            band_menu: self.band.menu,
            screen: self.selected_screen(),
            measure,
            catalog: self.catalog,
        };
        let layout = lay_out(&input);
        if layout != self.layout {
            self.beyond.forget();
        }
        self.layout = layout;
        // A sheet whose row or group no longer shows closes with it.
        if !self.layout.blocks.iter().any(|block| matches!(block, Block::Sheet(_))) {
            self.sheet = None;
        }
        if let Some(bounds) = self
            .pending_row
            .take()
            .and_then(|id| self.layout.row(id).map(|row| row.bounds))
        {
            self.scroll_into_view(bounds);
        }
        if let Some((id, shown)) = self.anchor.take()
            && let Some(row) = self.layout.row(id)
        {
            self.scroll = row.bounds.top - shown;
        }
        self.reveal_module_card();
        self.reveal_band_line();
        self.reveal_ring_line(measure);
        self.scroll = self.scroll.clamp(0.0, self.scroll_limit());
    }

    /// How far the content can scroll.
    pub(in crate::ui) fn scroll_limit(&self) -> f32 {
        let viewport = self.regions().viewport;
        (self.layout.height - viewport.height()).max(0.0).round()
    }

    /// Draw the content in the viewport.
    pub(in crate::ui) fn draw_content(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        self.relayout(context);
        self.colours.drawn = *palette;
        self.colours.start_button.wanted.clear();
        let viewport = self.regions().viewport;
        context.fill_rect(viewport, palette.surface_base)?;
        let by = viewport.top - self.scroll;
        let blocks = std::mem::take(&mut self.layout.blocks);
        let drawn = context.with_clip(viewport, |context| {
            self.draw_beyond(context, palette, &blocks, by)?;
            let mut scope = None;
            for (index, block) in blocks.iter().enumerate() {
                let first = self.hits.len();
                match block {
                    Block::Scope { bounds, lines } => {
                        scope = Some(ScopeBand {
                            bounds: *bounds,
                            lines,
                            until: bounds.bottom,
                            hits_at: self.hits.len(),
                        });
                    }
                    Block::Card {
                        bounds,
                        scope: true,
                    } => {
                        if let Some(band) = scope.as_mut() {
                            band.until = band.until.max(bounds.bottom);
                        }
                        if on_screen(block, viewport, by) {
                            self.draw_block(context, palette, block, by)?;
                        }
                    }
                    _ if on_screen(block, viewport, by) => self.draw_block(context, palette, block, by)?,
                    _ => self.place_beyond(index, block, by),
                }
                self.note_focus(index, first, blocks.len());
            }
            match scope {
                Some(band) => self.draw_scope(context, palette, &band, by),
                None => Ok(()),
            }
        });
        self.layout.blocks = blocks;
        drawn?;
        self.draw_thumb(context, palette)
    }

    fn draw_block(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        block: &Block,
        by: f32,
    ) -> Result<(), RenderError> {
        match block {
            Block::Banner { bounds, lines } => {
                let bounds = shifted(*bounds, by);
                context.fill_shape(
                    &self.plate(bounds, 6.0),
                    Fill::Solid(palette.surface_control),
                )?;
                context.fill_rect(
                    LogicalRect {
                        right: bounds.left + 3.0,
                        ..bounds
                    },
                    palette.text_secondary,
                )?;
                let glyph = LogicalRect {
                    left: bounds.left + 12.0,
                    top: bounds.top + 8.0,
                    right: bounds.left + 28.0,
                    bottom: bounds.top + 24.0,
                };
                context.stroke_glyph(
                    &glyph_set::LOCK,
                    glyph,
                    palette.text_secondary,
                    self.finish(),
                )?;
                for (index, line) in lines.iter().enumerate() {
                    let top = bounds.top + 8.0 + index as f32 * 16.0;
                    let line_box = LogicalRect {
                        left: bounds.left + 36.0,
                        top,
                        right: bounds.right - 12.0,
                        bottom: top + 16.0,
                    };
                    context.draw_text(
                        line,
                        TextStyle::Caption,
                        line_box,
                        palette.text_primary,
                        TextAlignment::Leading,
                    )?;
                }
            }
            Block::Condition { bounds, row, reason, lines } => {
                self.draw_condition(context, palette, (shifted(*bounds, by), lines), (*row, *reason))?;
            }
            Block::Group { bounds, title, sheet } => {
                self.draw_group(context, palette, (shifted(*bounds, by), title), *sheet)?;
            }
            Block::Sheet(sheet) => self.draw_sheet(context, palette, sheet, by)?,
            Block::Card { bounds, scope } => {
                self.draw_card(context, palette, shifted(*bounds, by), *scope)?;
            }
            Block::Well { bounds } => self.draw_well(context, palette, shifted(*bounds, by))?,
            Block::Head { bounds, version } => {
                self.draw_head(context, palette, shifted(*bounds, by), version)?;
            }
            Block::Row(row) => self.draw_row(context, palette, row, by)?,
            Block::Shortcuts(part) => self.draw_shortcut_block(context, palette, part, by)?,
            Block::Result { bounds, index, hit } => self.draw_result(context, palette, shifted(*bounds, by), (*index, hit))?,
            Block::Modules(part) => self.draw_modules_block(context, palette, part, by)?,
            Block::Nothing { bounds, text } => {
                context.draw_text(
                    text,
                    TextStyle::Body,
                    shifted(*bounds, by),
                    palette.text_secondary,
                    TextAlignment::Leading,
                )?;
            }
            // Pinned over the rows, so drawn after them.
            Block::Scope { .. } => {}
        }
        Ok(())
    }

    /// A plate in this style: rounded, or square on console.
    pub(in crate::ui) fn plate(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Rect(bounds),
        }
    }
}
