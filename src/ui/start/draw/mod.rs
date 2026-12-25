//! Drawing Start. The base frame holds the chrome (the frame, the search row,
//! the header or edit mode's toolbar, the page bar or its line, the side
//! panel) and, in Results or All apps, the list; the page of tiles, a folder's panel, a
//! name field, the menus, a tile flying home and the tiles of a reflow are
//! painted layers, and the shadow outside the panel is drawn into its own
//! click-through window. Every control's place is recorded as it is drawn,
//! so the pointer hits what is on screen.

// Submodules.
mod add_tile;
mod all_apps;
mod answer_swatch;
mod context_menu;
mod controls;
#[cfg(test)]
mod copy_budget_tests;
mod drag_cue;
mod edit_marks;
mod folder_panel;
mod footer_line;
mod format_line;
mod group;
mod header;
mod icon;
mod indicator;
mod jump_rows;
mod label;
mod lifted;
mod menu;
mod menu_fit;
mod menu_layout;
mod menu_rows;
mod name_field;
mod notch;
mod on_glass;
mod open_in_converter;
mod page;
mod page_bar;
mod page_marks;
mod panel;
mod panel_shape;
mod results;
mod results_parts;
mod routine_marks;
mod running_marks;
mod run_dialog;
mod search;
mod side_foot;
mod side_head;
mod side_marks;
mod side_panel;
mod snip_dot;
mod tab_hits;
mod tab_panel;
mod tile;
mod tile_face;
mod tip;
mod toolbar;
mod visiting;

// -- Crate Imports --
use super::geometry::PAGE_BLEED;
use super::layers::{MENU_KEY, PAGE_KEYS};
use super::layers_arrange::{CONTEXT_KEY, FIELD_KEY, FLIGHT_KEY, GROUP_REFLOW_KEYS, OVERLAY_KEY, REFLOW_KEYS};
use super::layers_cue::{CUE_KEY, TRACE_KEYS};
use super::{Start, Target};
use crate::config::StartItem;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalRect, RenderContext,
};

pub(super) use context_menu::CONTEXT_MARGIN;
pub(super) use edit_marks::on_badge;
pub(super) use group::requested_slots;
pub(super) use jump_rows::wanted_well_icons;
pub(super) use on_glass::Ground;
pub(super) use menu_layout::{START_JUMP_HEIGHTS, well_room};
pub use lifted::LIFT_MARGIN;
pub(super) use menu::MENU_MARGIN;
pub(super) use menu_fit::MenuFit;
pub use panel_shape::draw_start_shadow;
pub(in crate::ui) use answer_swatch::{CHECKER_DARK, CHECKER_LIGHT};
pub(in crate::ui) use panel_shape::{PREMIUM_RADIUS, corner_strip, flush_corners, flush_shape, panel_shape};

/// Draws one frame of Start with its layers.
pub struct StartPainter<'a> {
    pub start: &'a mut Start,
    pub palette: &'a Palette,
}

impl LayerPainter for StartPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let palette = self.start.ground_palette(self.palette);
        self.start.draw_base(context, &palette)?;
        self.start.motion.loading.take_from(None, context);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let palette = self.start.ground_palette(self.palette);
        self.start.build_scene(&palette)
    }

    fn settled_scene(&mut self) -> Option<LayerScene> {
        let shown = self.start.spinner_hosts();
        self.start.motion.loading.settled(&shown)
    }

    fn paint_layer(
        &mut self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        let start = &mut *self.start;
        // What opens over the page stands on an opaque ground of its own.
        let ground = start.ground_palette(self.palette);
        let (ink, finish) = (self.palette.text_secondary, start.finish());
        if start.motion.loading.paint(key, context, ink, finish)? {
            return Ok(());
        }
        if PAGE_KEYS.contains(&key) || key == OVERLAY_KEY {
            if key == OVERLAY_KEY {
                start.draw_folder_panel(context, self.palette)?;
            } else {
                start.draw_page(context, &ground)?;
            }
            start.motion.loading.take_from(Some(key), context);
            Ok(())
        } else if key == MENU_KEY {
            start.draw_power_menu(context, self.palette)
        } else if key == CONTEXT_KEY {
            start.draw_context_menu(context, self.palette)
        } else if key == FIELD_KEY {
            // In the search row the field has no plate of its own.
            let own = if start.renaming_in_search() { &ground } else { self.palette };
            start.draw_name_field(context, own)
        } else if key == super::layers::TIP_KEY {
            start.draw_tip(context, self.palette)
        } else if key == run_dialog::ASK_KEY {
            start.draw_ask(context, self.palette)
        } else if key == super::picker::PICKER_KEY {
            start.draw_picker(context, self.palette)
        } else if key == FLIGHT_KEY {
            start.draw_flight(context, &ground)
        } else if key == CUE_KEY {
            start.draw_cue_chip(context, self.palette)
        } else if TRACE_KEYS.iter().flatten().any(|trace| *trace == key) {
            start.draw_trace(context, &ground)
        } else if let Some(slot) = REFLOW_KEYS.iter().position(|reflow| *reflow == key) {
            start.draw_reflow_tile(context, &ground, false, slot)
        } else if let Some(slot) = GROUP_REFLOW_KEYS.iter().position(|reflow| *reflow == key) {
            start.draw_reflow_tile(context, self.palette, true, slot)
        } else {
            Ok(())
        }
    }
}

impl Start {
    /// The base frame: the panel and its chrome, and Home's controls, All
    /// apps, or the results.
    fn draw_base(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let geometry = self.geometry();
        self.hits.clear();
        self.draw_panel(context, palette, geometry)?;
        self.draw_search_row(context, palette)?;
        if self.in_results() {
            self.draw_results(context, palette, geometry)?;
        } else if self.arrange.all_apps.is_some() {
            self.draw_all_apps_header(context, palette, geometry)?;
            self.draw_page_bar(context, palette, geometry)?;
            self.draw_all_apps(context, palette)?;
        } else {
            self.draw_header(context, palette, geometry)?;
            self.draw_page_bar(context, palette, geometry)?;
            self.measure_strips(context);
            self.record_tile_hits(geometry.body);
            self.record_folder_hits();
        }
        self.draw_side_panel(context, palette, geometry)?;
        self.record_name_field_hits();
        self.fit_menus(context);
        self.record_context_menu_hits();
        if self.power_menu_open {
            self.record_power_menu_hits();
        }
        self.record_ask_hits(context);
        let measure = |text: &str, style| context.measure_text(text, style).width;
        self.account.tip_drawn = self.tip_layout(&measure);
        self.draw_panel_edge(context, palette, geometry.frame)?;
        self.draw_notch(context, palette)
    }

    /// The tiles' places on the current page, for the pointer, with edit
    /// mode's remove buttons and size handles above them. A tile past the
    /// body's edge is cut where the page's bleed ends, and only its visible
    /// part answers. The grid's empty space answers too, for its menu.
    pub(in crate::ui::start) fn record_tile_hits(&mut self, body: LogicalRect) {
        self.hits.push((body, Target::Grid));
        if self.current_items().is_empty() && self.arrange.drag.is_none() {
            let buttons = self.empty_page_buttons(body);
            self.hits.extend(buttons);
        }
        // Out of edit mode a label answers only its menu: it is no tile.
        let editing = self.arrange.editing;
        let places: Vec<(usize, LogicalRect)> = self.item_places();
        for (index, bounds) in &places {
            if bounds.top >= body.bottom {
                continue;
            }
            let visible = LogicalRect {
                bottom: bounds.bottom.min(body.bottom + PAGE_BLEED),
                ..*bounds
            };
            let target = match self.current_items().get(*index) {
                Some(StartItem::Label(_)) if !editing => Target::Label(*index),
                _ => Target::Tile(*index),
            };
            self.hits.push((visible, target));
        }
        self.record_panel_hits(body);
        if self.arrange.editing && self.arrange.drag.is_none() {
            self.record_edit_mark_hits(&places, body);
            self.record_visiting_hits(&places);
        }
        if let Some(bounds) = self.add_tile_place() {
            self.hits.push((bounds, Target::AddTile));
        }
    }
}
