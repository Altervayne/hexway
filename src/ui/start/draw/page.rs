//! The page layer: the tiles as the page shows them now (during a drag, the
//! other tiles where the drop pushes them, each outlined in the accent, and
//! the ghost at the cell the tile snaps to, outlined in the critical colour
//! when the page has no room for the drop), the merge ring and its live
//! preview over the tile a release would merge with, and the empty page.
//! The tiles of a reflow under way are left to their own layers.

// -- Crate Imports --
use super::tile::square;
use crate::config::{BarStyle, StartItem, TileSize};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::copy::folder_name;
use crate::ui::start::drag::DragTarget;
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::icons::tile_icon;
use crate::ui::start::tiles::{TileGlyph, tile_glyph};
use crate::ui::start::{Start, Target};

impl Start {
    /// Paint the current page.
    pub(super) fn draw_page(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        if self.in_results() || self.arrange.all_apps.is_some() {
            return Ok(());
        }
        let body = StartGeometry::of(self.size).body;
        let slots = self.preview_slots();
        if self.arrange.editing {
            self.draw_edit_grid(context, palette, body)?;
        }
        if let Some(bounds) = self.add_tile_place() {
            self.draw_add_tile(context, palette, bounds)?;
        }
        if slots.is_empty() {
            self.draw_empty_page(context, palette, body)?;
            return self.draw_edge_zones(context, palette, body);
        }
        let clip = LogicalRect {
            left: 0.0,
            top: body.top - 8.0,
            right: self.size.width,
            bottom: body.bottom,
        };
        let drag = self.arrange.drag.as_ref();
        let moving: Vec<usize> = self.motion.reflow.iter().map(|tile| tile.item).collect();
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
                if moving.contains(&index) {
                    continue;
                }
                let Some(item) = self.current_items().get(index) else {
                    continue;
                };
                // A label holds its cells but is no tile: it draws no plate.
                if matches!(item, StartItem::Label(_)) {
                    continue;
                }
                let merging = drag.is_some_and(|drag| {
                    drag.merge == Some(index) && drag.target == DragTarget::Page
                });
                if merging {
                    self.draw_merge_target(context, palette, item, bounds)?;
                    continue;
                }
                self.draw_item(context, palette, item, bounds, Target::Tile(index))?;
                if slot.pushed {
                    context.outline_shape(&self.tile_shape(bounds, slot.size), palette.accent)?;
                }
                if self.arrange.editing && drag.is_none() {
                    self.draw_edit_marks(context, palette, item, bounds, index)?;
                }
            }
            Ok(())
        })?;
        self.draw_edge_zones(context, palette, body)
    }

    /// The ghost: where the lifted tile lands, in its size; in the critical
    /// colour, with no wash, where the page has no room for the drop.
    fn draw_ghost(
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

    /// The tile a release would merge with: a folder keeps its look; a tile
    /// shows the folder it would make, its icon and the lifted one side by
    /// side, named "Folder". Either way a ring says it merges.
    fn draw_merge_target(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        match item {
            StartItem::Folder { .. } | StartItem::Label(_) => {
                self.draw_item(context, palette, item, bounds, Target::Grid)?;
            }
            StartItem::Tile(tile) => {
                let shape = self.tile_shape(bounds, tile.size);
                context.fill_shape(&shape, Fill::Solid(palette.plate_rest))?;
                let lifted = self.lifted_item();
                let left = square(bounds, 8.0, 14.0, 32.0);
                let right = square(bounds, 48.0, 14.0, 32.0);
                self.draw_icon(
                    context,
                    palette,
                    tile_glyph(tile),
                    left,
                    1.0,
                    tile_icon(tile).as_ref(),
                )?;
                if let Some(StartItem::Tile(lifted)) = &lifted {
                    self.draw_icon(
                        context,
                        palette,
                        tile_glyph(lifted),
                        right,
                        1.0,
                        tile_icon(lifted).as_ref(),
                    )?;
                } else {
                    self.draw_icon(context, palette, TileGlyph::Letter('?'), right, 1.0, None)?;
                }
                let name = LogicalRect {
                    left: bounds.left + 6.0,
                    top: bounds.top + 58.0,
                    right: bounds.right - 6.0,
                    bottom: bounds.top + 74.0,
                };
                context.draw_text(
                    &folder_name("", self.catalog),
                    TextStyle::Caption,
                    name,
                    palette.text_primary,
                    TextAlignment::Center,
                )?;
            }
        }
        let ring = LogicalRect {
            left: bounds.left + 2.0,
            top: bounds.top + 2.0,
            right: bounds.right - 2.0,
            bottom: bounds.bottom - 2.0,
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: ring,
                radius: 6.0,
            },
            BarStyle::Console => Shape::Rect(ring),
        };
        context.stroke_shape(&shape, 2.0, palette.accent)
    }

    /// The item the drag lifted, or the tile it lifted out of a folder.
    pub(in crate::ui::start) fn lifted_item(&self) -> Option<StartItem> {
        let drag = self.arrange.drag.as_ref()?;
        let item = self
            .layout
            .pages
            .get(drag.item.page)?
            .items
            .get(drag.item.index)?;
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
