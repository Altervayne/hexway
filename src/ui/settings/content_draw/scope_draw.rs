//! Drawing what says which bar the Screens page sets up: the band over the
//! selected screen's rows, with its action back to the map, and the cards,
//! whose rule ties the selected screen's rows to the band. The band pins
//! under the viewport's top while the selected screen's cards pass under it
//! and leaves with the last of them; its targets come ahead of the rows'.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::glyph_set;
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::layout::Block;
use crate::ui::settings::scope_layout::{SCOPE_INSET, SCOPE_TEXT_LEFT};
use crate::ui::settings::target::Target;

/// The band's gap under the viewport's top while it is pinned.
pub(in crate::ui) const PIN_GAP: f32 = 8.0;
/// The card rule's width, and its inset from the card's outline and ends.
const RULE_WIDTH: f32 = 3.0;
const RULE_INSET: f32 = 1.0;
const RULE_END: f32 = 8.0;

/// The scope band as the layout left it, scrolled by `by`: its bounds and
/// words, the bottom of the selected screen's last card, and where its
/// targets go in the hits.
pub(in crate::ui) struct ScopeBand<'a> {
    pub(in crate::ui) bounds: LogicalRect,
    pub(in crate::ui) lines: &'a [String],
    pub(in crate::ui) until: f32,
    pub(in crate::ui) hits_at: usize,
}

/// Where the band draws, down from the window's top: where it lies,
/// `natural`, until it scrolls past `PIN_GAP` under the viewport's top, where
/// it stays, never lower than `height` above `until`, the bottom of the
/// selected screen's last card, so it leaves with that card.
pub(in crate::ui) fn scope_top(natural: f32, height: f32, until: f32, viewport_top: f32) -> f32 {
    natural.max((viewport_top + PIN_GAP).min(until - height))
}

impl SettingsView {
    /// How much of the viewport's top the pinned band may cover over a row at
    /// `top` in the content: nothing above the band, else the band and its
    /// gaps.
    pub(in crate::ui) fn scope_cover(&self, top: f32) -> f32 {
        self.layout
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Scope { bounds, .. } if top >= bounds.bottom => {
                    Some(bounds.height() + PIN_GAP * 2.0)
                }
                _ => None,
            })
            .unwrap_or(0.0)
    }

    /// A group's card in `bounds`; a card of the selected screen's rows
    /// carries the rule inside its left edge.
    pub(in crate::ui) fn draw_card(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        scope: bool,
    ) -> Result<(), RenderError> {
        let (card, outline) = match self.style {
            BarStyle::Premium => (
                Shape::RoundedRect {
                    bounds,
                    radius: 8.0,
                },
                palette.stroke_subtle,
            ),
            BarStyle::Console => (Shape::Chamfer { bounds, cut: 8.0 }, palette.stroke_strong),
        };
        context.fill_shape(&card, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&card, outline)?;
        if scope {
            let rule = LogicalRect {
                left: bounds.left + RULE_INSET,
                top: bounds.top + RULE_END,
                right: bounds.left + RULE_INSET + RULE_WIDTH,
                bottom: bounds.bottom - RULE_END,
            };
            context.fill_rect(rule, palette.accent_wash_strong)?;
        }
        Ok(())
    }

    /// Draw the band, pinned over an underlay the rows slide under once it
    /// scrolls past the viewport's top, and put its targets ahead of the
    /// rows drawn after it, so a click on it never reaches a row beneath.
    pub(in crate::ui) fn draw_scope(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        band: &ScopeBand<'_>,
        by: f32,
    ) -> Result<(), RenderError> {
        let viewport = self.regions().viewport;
        let natural = band.bounds.top + by;
        let height = band.bounds.height();
        let top = scope_top(natural, height, band.until + by, viewport.top);
        let bounds = LogicalRect {
            top,
            bottom: top + height,
            ..band.bounds
        };
        // Out of view it is drawn all the same, for the focus to reach.
        let shows = bounds.bottom >= viewport.top && bounds.top <= viewport.bottom;
        let first = self.hits.len();
        let mut blocking = bounds;
        if top > natural && shows {
            blocking = LogicalRect {
                top: viewport.top,
                bottom: bounds.bottom + PIN_GAP,
                ..bounds
            };
            context.fill_rect(blocking, palette.surface_base)?;
        }
        context.fill_shape(
            &self.plate(bounds, 6.0),
            Fill::Solid(palette.surface_control),
        )?;
        context.fill_rect(
            LogicalRect {
                right: bounds.left + 3.0,
                ..bounds
            },
            palette.accent,
        )?;
        let glyph = LogicalRect {
            left: bounds.left + 12.0,
            top: bounds.top + 8.0,
            right: bounds.left + 28.0,
            bottom: bounds.top + 24.0,
        };
        context.stroke_glyph(
            &glyph_set::DESKTOP,
            glyph,
            palette.text_secondary,
            self.finish(),
        )?;
        for (index, line) in band.lines.iter().enumerate() {
            let line_top = bounds.top + 8.0 + index as f32 * 16.0;
            let line_box = LogicalRect {
                left: bounds.left + SCOPE_TEXT_LEFT,
                top: line_top,
                right: bounds.right - SCOPE_INSET,
                bottom: line_top + 16.0,
            };
            context.draw_text(
                line,
                TextStyle::Caption,
                line_box,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
        }
        self.draw_scope_action(context, palette, bounds)?;
        self.hits.push((blocking, Target::Scope));
        let drawn: Vec<_> = self.hits.drain(first..).collect();
        let at = band.hits_at.min(self.hits.len());
        self.hits.splice(at..at, drawn);
        Ok(())
    }

    /// "Change screen" at the band's right, on its first line.
    fn draw_scope_action(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let target = Target::ScopeChange;
        let text = self.catalog.text(copy::SCOPE_CHANGE);
        let width = context.measure_text(text, TextStyle::Caption).width.ceil();
        let right = bounds.right - SCOPE_INSET;
        let words = LogicalRect {
            left: right - width,
            top: bounds.top + 8.0,
            right,
            bottom: bounds.top + 24.0,
        };
        let hovered = self.hover == Some(target) || self.pressed == Some(target);
        let ink = if hovered {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        context.draw_text(
            text,
            TextStyle::Caption,
            words,
            ink,
            TextAlignment::Trailing,
        )?;
        let reach = LogicalRect {
            left: words.left - 6.0,
            top: words.top - 4.0,
            right: words.right + 6.0,
            bottom: words.bottom + 4.0,
        };
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, reach, 4.0)?;
        }
        self.hits.push((reach, target));
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PIN_GAP, scope_top};
    use crate::config::{BarStyle, ConfigFile};
    use crate::locale::Catalog;
    use crate::ui::settings::SettingsView;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::model_on_screens;

    #[test]
    fn the_band_pins_under_the_viewport_top_and_leaves_with_the_last_card() {
        let viewport_top = 100.0;
        assert_eq!(scope_top(300.0, 40.0, 900.0, viewport_top), 300.0);
        assert_eq!(
            scope_top(20.0, 40.0, 900.0, viewport_top),
            viewport_top + PIN_GAP
        );
        assert_eq!(scope_top(-400.0, 40.0, 130.0, viewport_top), 90.0);
    }

    #[test]
    fn only_a_row_under_the_band_keeps_clear_of_it() {
        let model = model_on_screens(&ConfigFile::default(), 2);
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        view.go_to(Page::Screens);
        view.relayout_with(&|text, _| text.len() as f32 * 7.0);
        let map = view.layout.row(RowId::ScreenMap).expect("the map").bounds;
        let edge = view.layout.row(RowId::ScreenEdge).expect("the edge").bounds;
        assert_eq!(view.scope_cover(map.top), 0.0);
        assert!(view.scope_cover(edge.top) >= 40.0 + PIN_GAP * 2.0);
    }
}
