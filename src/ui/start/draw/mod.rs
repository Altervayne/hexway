//! Drawing Start. The base frame holds the chrome (the panel, the search row,
//! the band, the header, the footer) and, in Results, the results; the page of
//! tiles and the power menu are painted layers, and the shadow outside the panel
//! is drawn into its own click-through window. Every control's place is
//! recorded as it is drawn, so the pointer hits what is on screen.

// Submodules.
mod controls;
mod home;
mod icon;
mod indicator;
mod menu;
mod panel;
mod panel_shape;
mod results;
mod results_parts;
mod search;
mod tile;

// -- Crate Imports --
use super::geometry::StartGeometry;
use super::layers::{MENU_KEY, PAGE_KEYS};
use super::tiles::placements;
use super::{Start, Target};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalRect, RenderContext,
};

pub(super) use menu::MENU_MARGIN;
pub use panel_shape::draw_start_shadow;

/// Draws one frame of Start with its layers.
pub struct StartPainter<'a> {
    pub start: &'a mut Start,
    pub palette: &'a Palette,
}

impl LayerPainter for StartPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.start.draw_base(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        self.start.build_scene(self.palette)
    }

    fn paint_layer(
        &mut self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        if PAGE_KEYS.contains(&key) {
            self.start.draw_page(context, self.palette)
        } else if key == MENU_KEY {
            self.start.draw_power_menu(context, self.palette)
        } else {
            Ok(())
        }
    }
}

impl Start {
    /// The base frame: the panel and its chrome, and Home's controls or the
    /// results.
    fn draw_base(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let geometry = StartGeometry::of(self.size);
        self.hits.clear();
        self.draw_panel(context, palette, geometry.panel)?;
        self.draw_search_row(context, palette)?;
        if self.in_results() {
            self.draw_results(context, palette, geometry)?;
        } else {
            self.draw_band(context, palette)?;
            self.draw_header(context, palette, geometry)?;
            self.draw_footer(context, palette, geometry)?;
            self.record_tile_hits(geometry.body);
        }
        if self.power_menu_open {
            self.record_power_menu_hits();
        }
        self.draw_panel_edge(context, palette, geometry.panel)
    }

    /// The tiles' places on the current page, for the pointer. A tile below
    /// the body's edge is cut off, and only its visible part answers.
    fn record_tile_hits(&mut self, body: LogicalRect) {
        let Some(page) = self.layout.pages.get(self.page) else {
            return;
        };
        for (index, placed) in placements(page).into_iter().enumerate() {
            let bounds = placed.bounds(body.left, body.top);
            if bounds.top >= body.bottom {
                continue;
            }
            let visible = LogicalRect {
                bottom: bounds.bottom.min(body.bottom),
                ..bounds
            };
            self.hits.push((visible, Target::Tile(index)));
        }
    }
}
