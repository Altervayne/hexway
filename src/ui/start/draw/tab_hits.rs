//! Where the current page's tab panels answer the pointer, measured as the
//! frame is drawn: each panel's strip (kept for the keys and a drag, which
//! aim at what is on screen), its band and well as the panel itself, its
//! pills over the band's full height, "More tabs", "+", and the shown tab's
//! items, cut past the grid's foot where the page's are.

// -- Crate Imports --
use crate::config::StartItem;
use crate::render::{LogicalRect, RenderContext, TextStyle};
use crate::ui::start::geometry::PAGE_BLEED;
use crate::ui::start::{Start, Target};

impl Start {
    /// Measure the strip of every tab panel on the current page where it
    /// shows now, its words measured once for the style and the scale.
    pub(super) fn measure_strips(&mut self, context: &RenderContext<'_>) {
        let mut widths = std::mem::take(&mut self.panels.widths);
        widths.keep_for(self.style, context.dpi_scale());
        self.measure_strips_by(&mut |text| {
            widths.width(text, || context.measure_text(text, TextStyle::Caption).width)
        });
        self.panels.widths = widths;
    }

    /// The same, the names measured by `measure` in the caption style.
    pub(in crate::ui::start) fn measure_strips_by(&mut self, measure: &mut dyn FnMut(&str) -> f32) {
        let places = self.item_places();
        let strips = places
            .into_iter()
            .filter_map(|(index, bounds)| match self.current_items().get(index) {
                Some(StartItem::Panel(panel)) => Some((index, self.measure_strip(measure, panel, bounds))),
                _ => None,
            })
            .collect();
        self.panels.strips = strips;
    }

    /// The panels' parts, for the pointer, above the page's items; the
    /// strips first measured.
    pub(super) fn record_panel_hits(&mut self, body: LogicalRect) {
        let mut hits = Vec::new();
        for (index, strip) in &self.panels.strips {
            let index = *index;
            if strip.panel.top >= body.bottom {
                continue;
            }
            hits.push((strip.band, Target::Tile(index)));
            hits.push((cut(strip.well, body), Target::Tile(index)));
            for (tab, pill) in &strip.pills {
                hits.push((LogicalRect { top: strip.band.top, bottom: strip.band.bottom, ..*pill }, Target::Pill(index, *tab)));
            }
            if let Some((more, _)) = &strip.more {
                hits.push((LogicalRect { top: strip.band.top, bottom: strip.band.bottom, ..*more }, Target::MoreTabs(index)));
            }
            if let Some(plus) = strip.plus {
                hits.push((LogicalRect { top: strip.band.top, bottom: strip.band.bottom, ..plus }, Target::AddTab(index)));
            }
            for inner in 0..self.inner_items(index).0.len() {
                if let Some(place) = self.inner_place(index, inner).filter(|place| place.top < body.bottom) {
                    hits.push((cut(place, body), Target::Inner(index, inner)));
                }
            }
        }
        self.hits.extend(hits);
    }
}

/// `rect` cut where the page's bleed past the grid's foot ends.
fn cut(rect: LogicalRect, body: LogicalRect) -> LogicalRect {
    LogicalRect {
        bottom: rect.bottom.min(body.bottom + PAGE_BLEED),
        ..rect
    }
}
