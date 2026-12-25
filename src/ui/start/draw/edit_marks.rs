//! Edit mode's marks on each item, on the page and in the tab a panel shows
//! alike: a thin frame inside a tile or a group (a label outlines its own
//! cells), a remove button over its top-right corner (none on a `config.ini`
//! launcher's tile), the corner L of its size handle on every item but a
//! small tile, a group of one cell included, and a ring on a picked tile.
//! The buttons answer the pointer above the item under them: the L its own
//! arms and 4 DIP more to the corner, so a one-cell group's centre still
//! moves it, and the remove button only inside the circle it draws.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::geometry::PAGE_BLEED;
use crate::ui::start::tiles::plate_of;
use crate::ui::start::{Start, Target};

/// The remove button: 20 across, its corner 6 past the tile's.
const BADGE: f32 = 20.0;
const BADGE_OUT: f32 = 6.0;
/// The size handle's L: its arms, how far in from the corner, and the
/// square it answers in that corner.
const HANDLE_ARM: f32 = 8.0;
const HANDLE_IN: f32 = 4.0;
const HANDLE_HIT: f32 = HANDLE_ARM + HANDLE_IN;

/// The remove button's box for a tile in `bounds`.
pub(super) fn badge_box(bounds: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: bounds.right - BADGE + BADGE_OUT,
        top: bounds.top - BADGE_OUT,
        right: bounds.right + BADGE_OUT,
        bottom: bounds.top - BADGE_OUT + BADGE,
    }
}

/// Where the size handle of an item in `bounds` answers: its L and 4 DIP
/// more to the corner.
fn handle_box(bounds: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: bounds.right - HANDLE_HIT,
        top: bounds.bottom - HANDLE_HIT,
        ..bounds
    }
}

fn removable(item: &StartItem) -> bool {
    !matches!(item, StartItem::Tile(tile) if tile.locked)
}

/// Whether `item` has a size handle: every item but a small tile and a tab
/// panel, whose well's corner is its grip.
fn resizable(item: &StartItem) -> bool {
    !matches!(item, StartItem::Tile(tile) if tile.size == TileSize::Small) && !matches!(item, StartItem::Panel(_))
}

/// A tab panel's grip, for the pointer: 14 square, from 8 inside the well's
/// corner, so it wins its overlap with a tile's handle and with a neighbour;
/// cut at `foot`, where the page stops drawing.
pub(in crate::ui::start) fn grip_box(well: LogicalRect, foot: f32) -> LogicalRect {
    LogicalRect {
        left: well.right - 8.0,
        top: well.bottom - 8.0,
        right: well.right + 6.0,
        bottom: (well.bottom + 6.0).min(foot),
    }
}

/// Whether `point` is inside the remove button `badge` draws: its circle on
/// premium, its rounded square on console.
pub(in crate::ui::start) fn on_badge(style: BarStyle, badge: LogicalRect, point: LogicalPoint) -> bool {
    match style {
        BarStyle::Premium => {
            let (center_x, center_y) = ((badge.left + badge.right) / 2.0, (badge.top + badge.bottom) / 2.0);
            (point.x - center_x).hypot(point.y - center_y) <= BADGE / 2.0
        }
        BarStyle::Console => badge.contains(point),
    }
}

impl Start {
    /// How low something laid over `item` in `bounds` may reach and leave its
    /// size handle free to press: the handle's top in edit mode, else its
    /// foot.
    pub(in crate::ui::start) fn clear_of_handle(&self, item: &StartItem, bounds: LogicalRect) -> f32 {
        match self.arrange.editing && resizable(item) {
            true => handle_box(bounds).top,
            false => bounds.bottom,
        }
    }

    /// The marks of the item `index`, drawn in `bounds`.
    pub(super) fn draw_edit_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let picked = self.arrange.selection.contains(&index);
        self.draw_marks(context, palette, item, bounds, (picked, resizable(item)))
    }

    /// The marks of an item in a tab, as on the page: its frame, its remove
    /// button and its size handle.
    pub(super) fn draw_inner_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        self.draw_marks(context, palette, item, bounds, (false, resizable(item)))
    }

    /// An item's frame, its remove button, its pick ring when `picked`, and
    /// its size handle when it has one here.
    fn draw_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        (picked, handle): (bool, bool),
    ) -> Result<(), RenderError> {
        let size = plate_of(item);
        if !matches!(item, StartItem::Label(_) | StartItem::Panel(_)) {
            context.outline_shape(&self.tile_shape(bounds, size), palette.stroke_strong)?;
        }
        if picked {
            let inner = LogicalRect {
                left: bounds.left + 1.0,
                top: bounds.top + 1.0,
                right: bounds.right - 1.0,
                bottom: bounds.bottom - 1.0,
            };
            context.stroke_shape(&self.tile_shape(inner, size), 2.0, palette.text_primary)?;
        }
        if removable(item) {
            self.draw_remove_badge(context, palette, badge_box(bounds))?;
        }
        if handle {
            let pixel = context.dpi_scale().device_pixel();
            let corner_x = bounds.right - HANDLE_IN;
            let corner_y = bounds.bottom - HANDLE_IN;
            let across = LogicalRect {
                left: corner_x - HANDLE_ARM,
                top: corner_y - pixel,
                right: corner_x,
                bottom: corner_y,
            };
            let down = LogicalRect {
                left: corner_x - pixel,
                top: corner_y - HANDLE_ARM,
                right: corner_x,
                bottom: corner_y,
            };
            context.fill_rect(across, palette.text_secondary)?;
            context.fill_rect(down, palette.text_secondary)?;
        }
        Ok(())
    }

    /// A remove button in `badge`: a circle on premium, a rounded square on
    /// console, with its cross.
    pub(super) fn draw_remove_badge(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        badge: LogicalRect,
    ) -> Result<(), RenderError> {
        let radius = match self.style {
            BarStyle::Premium => BADGE / 2.0,
            BarStyle::Console => 2.0,
        };
        let palette = self.solid_palette(palette);
        let plate = Shape::RoundedRect { bounds: badge, radius };
        context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&plate, palette.stroke_strong)?;
        let glyph_box = LogicalRect {
            left: badge.left + 5.0,
            top: badge.top + 5.0,
            right: badge.right - 5.0,
            bottom: badge.bottom - 5.0,
        };
        context.stroke_glyph(&glyph_edit::CLOSE, glyph_box, palette.text_secondary, self.finish())
    }

    /// The size handles and panels' grips, then above them every remove
    /// button, for the pointer: a remove button wins only inside the circle
    /// it draws, so a grip under its box's corner still answers there.
    pub(super) fn record_edit_mark_hits(
        &mut self,
        places: &[(usize, LogicalRect)],
        body: LogicalRect,
    ) {
        let mut badges: Vec<(LogicalRect, Target)> = Vec::new();
        for (index, bounds) in places {
            if bounds.top >= body.bottom {
                continue;
            }
            let Some(item) = self.current_items().get(*index) else {
                continue;
            };
            let (has_handle, can_remove) = (resizable(item), removable(item));
            if has_handle {
                self.hits.push((handle_box(*bounds), Target::ResizeHandle(*index)));
            }
            let well = self.panels.strips.iter().find(|(at, _)| at == index).map(|(_, strip)| strip.well);
            if let Some(well) = well {
                // The items in the shown tab answer as the page's do; the
                // grip, pushed after their handles, wins its overlap.
                for inner in 0..self.inner_items(*index).0.len() {
                    let Some(held) = self.inner_items(*index).0.get(inner) else {
                        continue;
                    };
                    let (sized, removed) = (resizable(held), removable(held));
                    let Some(place) = self.inner_place(*index, inner).filter(|place| place.top < body.bottom) else {
                        continue;
                    };
                    if sized {
                        self.hits.push((handle_box(place), Target::InnerHandle(*index, inner)));
                    }
                    if removed {
                        badges.push((badge_box(place), Target::InnerRemove(*index, inner)));
                    }
                }
                self.hits.push((grip_box(well, body.bottom + PAGE_BLEED), Target::Grip(*index)));
            }
            if can_remove {
                // The pointer test narrows the box to the circle drawn in it.
                badges.push((badge_box(*bounds), Target::RemoveBadge(*index)));
            }
        }
        self.hits.extend(badges);
    }
}
