//! A tab panel on the page: the recessed well (a darker tray than the
//! panel's surface, its hairline stronger and the page's dots inside it in
//! edit mode) holding the shown tab's tiles, groups and labels at their own
//! cells, and over it the strip of pills (the shown one neutral dark glass,
//! never the accent), "More tabs" with its count and chevron, and in edit
//! mode "+" and the resize grip, the well's own corner stroked heavier. An
//! empty tab says how to fill it.

// -- Crate Imports --
use crate::config::{BarStyle, StartPanel, StartTab};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::copy::tab_name;
use crate::ui::glyphs::{glyph_edit, glyph_tools};
use crate::ui::start::drag::{DragTarget, Spot};
use crate::ui::start::flow::Placed;
use crate::ui::start::layers_cue::{pill_ring, pill_ring_radius};
use crate::ui::start::start_copy::EMPTY_TAB;
use crate::ui::start::tab_panel::{PILL_HEIGHT, Strip, chevron_box, layout_strip, more_width, pill_width};
use crate::ui::start::{Start, Target};

/// The well's corner, and the square of it the grip strokes.
const WELL_RADIUS: f32 = 12.0;
const GRIP_SIDE: f32 = 24.0;

impl Start {
    /// The name a tab shows: its own, or the one Hexway words by its place.
    pub(in crate::ui::start) fn tab_label(&self, tab: &StartTab, index: usize) -> String {
        match tab.name.is_empty() {
            true => tab_name(index + 1, self.catalog),
            false => tab.name.clone(),
        }
    }

    /// The parts of `panel` with its cells in `bounds`, its names measured
    /// by `measure` in the caption style.
    pub(in crate::ui::start) fn measure_strip(
        &self,
        measure: &mut dyn FnMut(&str) -> f32,
        panel: &StartPanel,
        bounds: LogicalRect,
    ) -> Strip {
        let widths: Vec<f32> = panel
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| pill_width(measure(&self.styled(&self.tab_label(tab, index)))))
            .collect();
        // "More tabs" counts at most every tab.
        let mores: Vec<f32> = (0..=widths.len()).map(|count| more_width(measure(&count.to_string()))).collect();
        let more = |count: usize| mores[count.min(mores.len() - 1)];
        layout_strip(bounds, &widths, self.shown_tab_of(panel), self.arrange.editing, &more)
    }

    /// The well's shape: rounded on premium, its corners cut on console.
    pub(in crate::ui::start) fn well_shape(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: WELL_RADIUS,
            },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: WELL_RADIUS,
            },
        }
    }

    /// A pill's shape at `bounds`.
    fn pill_shape(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: PILL_HEIGHT / 2.0,
            },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
        }
    }

    /// `panel` with its cells in `bounds`, as the control `target`: the
    /// panel's own place on the page when it is one.
    pub(in crate::ui::start) fn draw_tab_panel(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        panel: &StartPanel,
        bounds: LogicalRect,
        target: Target,
    ) -> Result<(), RenderError> {
        let index = match target {
            Target::Tile(index) => Some(index),
            _ => None,
        };
        // The strip as this frame measured it, or measured here for a panel
        // drawn away from its place.
        let kept = index.and_then(|index| self.strip_of(index)).filter(|strip| strip.panel == bounds).cloned();
        let strip = match kept {
            Some(strip) => strip,
            None => self.measure_strip(&mut |text| context.measure_text(text, TextStyle::Caption).width, panel, bounds),
        };
        let editing = self.arrange.editing;
        let well = self.well_shape(strip.well);
        let tray = self.glass_under(palette).map_or(palette.surface_base, |glass| glass.aside);
        context.fill_shape(&well, Fill::Solid(tray))?;
        let edge = if editing { palette.stroke_strong } else { palette.stroke_subtle };
        context.outline_shape(&well, edge)?;
        let shown = self.shown_tab_of(panel);
        let slots = panel.tabs.get(shown).map(|tab| self.tab_slots(index, tab, shown)).unwrap_or_default();
        let place_of = |placed: Placed| Placed { row: placed.row + 1, ..placed }.bounds(bounds.left, bounds.top);
        if editing {
            let body = self.geometry().body;
            let bare = self.seen_through(palette, slots.iter().map(|slot| place_of(slot.placed)));
            context.with_clip(strip.well, |context| self.draw_edit_grid(context, palette, body, &bare))?;
        }
        for (tab, pill) in &strip.pills {
            self.draw_pill(context, palette, panel, (index, *tab), *pill, *tab == shown)?;
        }
        if let Some(marker) = index.and_then(|index| self.tab_insert_marker(index)) {
            context.fill_shape(&Shape::Rect(marker), Fill::Solid(palette.accent))?;
        }
        if let Some((more, folded)) = &strip.more {
            let held = index.is_some_and(|index| self.panels.more_open == Some(index) && self.arrange.menu.is_some());
            if held || self.pressed == index.map(Target::MoreTabs) {
                context.fill_shape(&self.pill_shape(*more), Fill::Solid(palette.plate_hover))?;
            }
            let palette = self.plate_palette(palette, held || self.pressed == index.map(Target::MoreTabs));
            let count = folded.len().to_string();
            let count_width = context.measure_text(&count, TextStyle::Caption).width;
            let words = LogicalRect {
                left: more.left + 10.0,
                right: more.left + 12.0 + count_width,
                ..*more
            };
            context.draw_text(&count, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
            let chevron = chevron_box(*more, count_width);
            context.stroke_glyph(&glyph_tools::CHEVRON_DOWN, chevron, palette.text_secondary, self.finish())?;
            if index.is_some_and(|index| self.focus == Some(Target::MoreTabs(index))) {
                self.draw_focus(context, palette, *more, PILL_HEIGHT / 2.0)?;
            }
        }
        if let Some(plus) = strip.plus {
            if self.pressed == index.map(Target::AddTab) {
                context.fill_shape(&self.pill_shape(plus), Fill::Solid(palette.plate_pressed))?;
            }
            let glyph = LogicalRect {
                left: plus.left + 8.0,
                top: plus.top + 8.0,
                right: plus.right - 8.0,
                bottom: plus.bottom - 8.0,
            };
            context.stroke_glyph(&glyph_edit::PLUS, glyph, palette.text_secondary, self.finish())?;
        }
        let Some(tab) = panel.tabs.get(shown) else {
            return Ok(());
        };
        // A drop planned here takes the empty tab's place.
        if slots.is_empty() {
            self.draw_empty_tab(context, palette, strip.well)?;
        }
        let drag = self.arrange.drag.as_ref();
        for slot in slots {
            let place = place_of(slot.placed);
            let (Some(inner), Some(index)) = (slot.item, index) else {
                if slot.item.is_none() && drag.is_some_and(|drag| drag.target == DragTarget::Page) {
                    let fits = drag.and_then(|drag| drag.plan.as_ref()).is_none_or(|plan| plan.fits());
                    self.draw_ghost(context, palette, place, slot.size, fits)?;
                }
                if let Some(item) = slot.item.and_then(|inner| tab.items.get(inner)) {
                    self.draw_item(context, palette, item, place, Target::Grid)?;
                }
                continue;
            };
            let Some(item) = tab.items.get(inner) else {
                continue;
            };
            let spot = Spot { index, inner: Some(inner) };
            // An item sliding to its cell draws on its own layer.
            if self.motion.reflow.iter().any(|tile| tile.item == spot && tile.group_tile.is_none()) {
                continue;
            }
            if let Some(cue) = drag.and_then(|drag| drag.merge_cue()).filter(|cue| cue.spot == spot) {
                self.draw_merge_target(context, palette, item, place, cue.ready)?;
                continue;
            }
            self.draw_item(context, palette, item, place, Target::Inner(index, inner))?;
            if slot.pushed {
                context.outline_shape(&self.tile_shape(place, slot.size), palette.accent)?;
            }
            if editing && drag.is_none() {
                self.draw_inner_marks(context, palette, item, place)?;
            }
        }
        if editing {
            let resizing = index.is_some_and(|index| self.resizing_panel(index));
            let ink = if resizing {
                palette.accent
            } else if index.is_some_and(|index| self.hover == Some(Target::Grip(index))) {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            self.draw_grip(context, strip.well, ink)?;
        }
        if index.is_some_and(|index| self.focus == Some(Target::Tile(index))) {
            let ring = LogicalRect {
                top: bounds.top,
                ..strip.well
            };
            self.draw_focus(context, palette, ring, WELL_RADIUS)?;
        }
        Ok(())
    }

    /// One pill: the shown one on its dark glass, framed on console; one a
    /// drag's hold is done on ringed in the accent.
    fn draw_pill(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        panel: &StartPanel,
        (index, tab): (Option<usize>, usize),
        pill: LogicalRect,
        shown: bool,
    ) -> Result<(), RenderError> {
        if index.is_some_and(|index| self.renaming_tab(index, tab)) {
            return Ok(());
        }
        let shape = self.pill_shape(pill);
        let target = index.map(|index| Target::Pill(index, tab));
        if shown || (target.is_some() && self.pressed == target) {
            let fill = if shown { palette.surface_pressed } else { palette.plate_pressed };
            context.fill_shape(&shape, Fill::Solid(fill))?;
            if shown && self.style == BarStyle::Console {
                context.outline_shape(&shape, palette.stroke_strong)?;
            }
        }
        // While the hold runs its trace draws above the page; once done the
        // ring stays closed.
        if index.is_some_and(|index| self.pill_hold_done(index, tab)) {
            self.draw_ring(context, palette, pill_ring(pill), pill_ring_radius(self.style))?;
        }
        let lit = target.is_some() && self.pressed == target;
        let ink = if shown { palette.text_primary } else { self.plate_palette(palette, lit).text_secondary };
        let words = LogicalRect {
            left: pill.left + 12.0,
            right: pill.right - 12.0,
            ..pill
        };
        let label = self.styled(&self.tab_label(&panel.tabs[tab], tab));
        context.draw_text(&label, TextStyle::Caption, words, ink, TextAlignment::Center)?;
        if target.is_some() && self.focus == target {
            self.draw_focus(context, palette, pill, PILL_HEIGHT / 2.0)?;
        }
        Ok(())
    }

    /// The resize grip: the well's own outline, stroked 2 DIP and clipped to
    /// its bottom-right corner, so it follows the curve or the cut.
    fn draw_grip(&self, context: &mut RenderContext<'_>, well: LogicalRect, ink: crate::render::Color) -> Result<(), RenderError> {
        let corner = LogicalRect {
            left: well.right - GRIP_SIDE,
            top: well.bottom - GRIP_SIDE,
            ..well
        };
        let shape = self.well_shape(well);
        context.with_clip(corner, |context| context.stroke_shape(&shape, 2.0, ink))
    }

    /// An empty tab's line, under the empty page's hexagon when the tab is
    /// three rows tall or more.
    fn draw_empty_tab(&self, context: &mut RenderContext<'_>, palette: &Palette, well: LogicalRect) -> Result<(), RenderError> {
        let middle = ((well.left + well.right) / 2.0).round();
        let line_top = ((well.top + well.bottom) / 2.0 - 8.0).round();
        if well.height() >= 3.0 * 48.0 {
            let hexagon = Shape::Hexagon {
                bounds: LogicalRect {
                    left: middle - 20.0,
                    top: line_top - 47.0,
                    right: middle + 20.0,
                    bottom: line_top - 12.0,
                },
                point_depth: 10.0,
                axis: ShapeAxis::Horizontal,
            };
            context.outline_shape(&hexagon, palette.stroke_strong)?;
        }
        let line = LogicalRect {
            left: well.left + 8.0,
            top: line_top,
            right: well.right - 8.0,
            bottom: line_top + 16.0,
        };
        context.draw_text(self.text(EMPTY_TAB), TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Center)
    }
}
