//! The page layer: the items as the page shows them now (during a drag, the
//! other items where the drop pushes them, each outlined in the accent, and
//! the ghost at the cell the tile snaps to, outlined in the critical colour
//! when the page has no room for the drop; while a group or a label is
//! resized, the ghost of its new footprint with its readout; while a side
//! panel item is held over it, the tile it would pin), the target a release
//! would merge with and its ring once the hold is done, and the empty page.
//! The items of a reflow under way are left to their own layers.

// -- Crate Imports --
use super::group::GroupExtras;
use crate::config::{BarStyle, StartItem, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::copy::folder_name;
use crate::ui::start::drag::{DragTarget, Spot};
use crate::ui::start::flow::{PITCH, Placed};
use crate::ui::start::geometry::PAGE_BLEED;
use crate::ui::start::layers::page_layer_bounds;
use crate::ui::start::side::{PINNED, SideDrop};
use crate::ui::start::start_copy::TOO_SMALL_FOR;
use crate::ui::start::{Start, Target};

impl Start {
    /// Paint the current page.
    pub(super) fn draw_page(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        if !self.page_content_shows() {
            return Ok(());
        }
        let geometry = self.geometry();
        let body = geometry.body;
        let slots = self.preview_slots();
        if self.arrange.editing {
            // A tab panel's well holds its own dots.
            let mut bare: Vec<LogicalRect> = self.panels.strips.iter().map(|(_, strip)| strip.well).collect();
            bare.extend(self.seen_through(palette, slots.iter().map(|slot| slot.placed.bounds(body.left, body.top))));
            bare.extend(self.seen_through(palette, self.add_tile_place().into_iter()));
            self.draw_edit_grid(context, palette, body, &bare)?;
        }
        if let Some(bounds) = self.add_tile_place() {
            self.draw_add_tile(context, palette, bounds)?;
        }
        if slots.is_empty() {
            self.draw_empty_page(context, palette, body)?;
            return self.draw_edge_zones(context, palette);
        }
        let clip = page_layer_bounds(body, geometry.column);
        let drag = self.arrange.drag.as_ref();
        let moving: Vec<Spot> =
            self.motion.reflow.iter().filter(|tile| tile.group_tile.is_none()).map(|tile| tile.item).collect();
        context.with_clip(clip, |context| {
            for slot in &slots {
                let bounds = slot.placed.bounds(body.left, body.top);
                if bounds.top >= body.bottom {
                    continue;
                }
                let Some(index) = slot.item else {
                    if drag.is_some_and(|drag| drag.target == DragTarget::Page) {
                        let fits = drag
                            .and_then(|drag| drag.plan.as_ref())
                            .is_none_or(|plan| plan.fits());
                        self.draw_ghost(context, palette, bounds, slot.size, fits)?;
                    }
                    continue;
                };
                if moving.contains(&Spot::page(index)) {
                    continue;
                }
                let Some(item) = self.current_items().get(index) else {
                    continue;
                };
                let merging = drag
                    .and_then(|drag| drag.merge_cue())
                    .filter(|cue| cue.spot == Spot::page(index));
                if let Some(cue) = merging {
                    self.draw_merge_target(context, palette, item, bounds, cue.ready)?;
                    continue;
                }
                let target = match item {
                    StartItem::Label(_) if !self.arrange.editing => Target::Label(index),
                    _ => Target::Tile(index),
                };
                self.draw_item(context, palette, item, bounds, target)?;
                if slot.pushed {
                    context.outline_shape(&self.tile_shape(bounds, slot.size), palette.accent)?;
                }
                // An item taller than the rows shown is cut by the layer, a
                // fold line across it where it continues.
                if bounds.bottom > body.bottom + PAGE_BLEED {
                    let pixel = context.dpi_scale().device_pixel();
                    let fold = LogicalRect { top: body.bottom + 4.0, bottom: body.bottom + 4.0 + pixel, ..bounds };
                    context.fill_rect(fold, palette.stroke_strong)?;
                }
                if self.arrange.editing && drag.is_none() {
                    self.draw_edit_marks(context, palette, item, bounds, index)?;
                    self.draw_visiting_mark(context, palette, item, bounds, index)?;
                }
            }
            self.draw_resize_ghost(context, palette, body)?;
            self.draw_pin_ghost(context, palette, body)
        })?;
        self.draw_edge_zones(context, palette)
    }

    /// While a side panel item is dragged over the grid: the medium tile it
    /// would pin, in the critical colour where the page has no room there.
    fn draw_pin_ghost(&self, context: &mut RenderContext<'_>, palette: &Palette, body: LogicalRect) -> Result<(), RenderError> {
        let Some(SideDrop::Grid { cell }) = self.arrange.side_drag.and_then(|drag| drag.drop) else {
            return Ok(());
        };
        let bounds = Placed::from(crate::config::cell_at(cell, PINNED)).bounds(body.left, body.top);
        self.draw_ghost(context, palette, bounds, TileSize::Medium, self.pin_fits(cell))
    }

    /// While a group's, a label's or a tab panel's handle is dragged: the
    /// ghost at the footprint it asks for (in the critical colour when the
    /// page cannot hold what it pushes, or a tab what it holds) and the
    /// readout in its middle.
    fn draw_resize_ghost(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        body: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(drag) = self.arrange.drag.as_ref() else {
            return Ok(());
        };
        let Some(plan) = drag.plan.as_ref().filter(|_| drag.freeform.is_some()) else {
            return Ok(());
        };
        // In a tab the ghost sits on the tab's own grid, under the strip.
        let origin = match plan.tab {
            None => (body.left, body.top),
            Some((panel, _)) => match self.strip_of(panel) {
                Some(strip) => (strip.panel.left, strip.panel.top + PITCH),
                None => return Ok(()),
            },
        };
        let ghost = Placed::from(crate::config::cell_at(plan.anchor, drag.footprint));
        let bounds = ghost.bounds(origin.0, origin.1);
        let note = self
            .resize_blocked_by()
            .map(|tab| self.catalog.fill(TOO_SMALL_FOR, [tab.as_str()]));
        self.draw_ghost(context, palette, bounds, drag.size, plan.fits() && note.is_none())?;
        self.draw_size_readout(context, palette, bounds, drag.footprint, note.as_deref())
    }

    /// The ghost: where the lifted tile lands, in its size; in the critical
    /// colour, with no wash, where the page has no room for the drop.
    pub(super) fn draw_ghost(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        size: TileSize,
        fits: bool,
    ) -> Result<(), RenderError> {
        let shape = self.tile_shape(bounds, size);
        if !fits {
            return context.stroke_shape(&shape, 2.0, palette.status_critical);
        }
        context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
        context.outline_shape(&shape, palette.accent)
    }

    /// The tile or group a release would merge with. While the hold runs it
    /// keeps its own look, its trace drawn above the page; once the hold is
    /// done a tile is drawn as the group it becomes, at its own footprint
    /// (its icon, then the lifted one, named as an unnamed group), and a
    /// group keeps its look with the slot the tile would take outlined. Then
    /// the ring closes round it.
    pub(super) fn draw_merge_target(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        ready: bool,
    ) -> Result<(), RenderError> {
        if !ready {
            return self.draw_item(context, palette, item, bounds, Target::Grid);
        }
        match item {
            StartItem::Folder { .. } => {
                let extras = GroupExtras {
                    slot_ghost: true,
                    hint: false,
                };
                self.draw_item_with(context, palette, item, bounds, Target::Grid, extras)?;
            }
            StartItem::Tile(tile) => {
                let mut held = vec![tile.clone()];
                if let Some(StartItem::Tile(lifted)) = self.lifted_item() {
                    held.push(lifted);
                }
                let group = StartItem::Folder {
                    name: folder_name("", self.catalog),
                    size: tile.size.footprint(),
                    tiles: held,
                    hidden: 0,
                    record: String::new(),
                };
                self.draw_item(context, palette, &group, bounds, Target::Grid)?;
            }
            StartItem::Label(_) | StartItem::Panel(_) => self.draw_item(context, palette, item, bounds, Target::Grid)?,
        }
        self.draw_merge_ring(context, palette, bounds)
    }

    /// The item the drag lifted, or the tile it lifted out of a folder.
    pub(in crate::ui::start) fn lifted_item(&self) -> Option<StartItem> {
        let drag = self.arrange.drag.as_ref()?;
        let item = self.addressed_item(&drag.item)?;
        match (item, drag.item.folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inner)) => {
                tiles.get(inner).cloned().map(StartItem::Tile)
            }
            (item, _) => Some(item.clone()),
        }
    }

    /// A tile's plate shape at its size.
    pub(super) fn tile_shape(&self, bounds: LogicalRect, size: TileSize) -> Shape {
        match (self.style, size) {
            (BarStyle::Premium, TileSize::Small) => Shape::RoundedRect {
                bounds,
                radius: 6.0,
            },
            (BarStyle::Premium, _) => Shape::RoundedRect {
                bounds,
                radius: 8.0,
            },
            (BarStyle::Console, TileSize::Small) => Shape::Chamfer { bounds, cut: 4.0 },
            (BarStyle::Console, _) => Shape::Chamfer { bounds, cut: 8.0 },
        }
    }
}
