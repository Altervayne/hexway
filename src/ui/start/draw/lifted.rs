//! An item out of its slot: lifted into the drag window (elev-2, with accent
//! ticks, or the console's brackets; over a merge target, once the pointer
//! settles, drawn natively at half size, icon only, so the target's trace
//! and preview stay in sight; the cue's chip drawn again above it), flying
//! home after a cancel, or sliding to a new place in a reflow. The drag
//! window's opacity says outside or merging; the drawing is the same.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow};
use crate::ui::start::drag_page::Rendition;
use crate::ui::start::icons::tile_icon;
use crate::ui::start::tiles::{TileGlyph, box_size, merging_icon_side, tile_glyph};
use crate::ui::start::{Start, Target};

/// Room around a lifted tile in the drag window for its shadow.
pub const LIFT_MARGIN: f32 = 40.0;

impl Start {
    /// Draw the lifted tile into the drag window, its box's top-left at
    /// `origin`, as `rendition` shows it.
    pub fn paint_lifted(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        origin: LogicalPoint,
        rendition: Rendition,
    ) -> Result<(), RenderError> {
        let (Some(item), Some(drag)) = (self.lifted_item(), self.arrange.drag.as_ref()) else {
            return Ok(());
        };
        let size = drag.size;
        let (width, height) = box_size(drag.footprint);
        let half = rendition == Rendition::Merging;
        let (width, height) = if half {
            (width / 2.0, height / 2.0)
        } else {
            (width, height)
        };
        let bounds = LogicalRect {
            left: origin.x,
            top: origin.y,
            right: origin.x + width,
            bottom: origin.y + height,
        };
        let shape = match item {
            StartItem::Label(_) => self.label_box(bounds),
            _ => self.tile_shape(bounds, size),
        };
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 12.0 },
                blur: 32.0,
                color: palette.shadow_key,
            },
        )?;
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 6.0,
                color: palette.shadow_ambient,
            },
        )?;
        if half {
            context.fill_shape(&shape, Fill::Solid(palette.plate_rest))?;
            let side = merging_icon_side(drag.footprint);
            let icon = LogicalRect {
                left: (bounds.left + (width - side) / 2.0).round(),
                top: (bounds.top + (height - side) / 2.0).round(),
                right: (bounds.left + (width - side) / 2.0).round() + side,
                bottom: (bounds.top + (height - side) / 2.0).round() + side,
            };
            match &item {
                StartItem::Tile(tile) => {
                    self.draw_icon(context, palette, tile_glyph(tile), icon, 1.0, tile_icon(tile, &self.apps).as_ref())?;
                }
                StartItem::Folder { .. } | StartItem::Label(_) | StartItem::Panel(_) => {
                    self.draw_icon(context, palette, TileGlyph::Letter('#'), icon, 1.0, None)?;
                }
            }
        } else {
            let shown = match item {
                StartItem::Tile(tile) => StartItem::Tile(crate::config::StartTile { size, ..tile }),
                folder => folder,
            };
            self.draw_item(context, palette, &shown, bounds, Target::Grid)?;
            self.draw_lift_marks(context, palette, bounds)?;
        }
        // The cue's chip shows above the lifted tile, where the two meet.
        match self.lifted() {
            Some(lifted) => self.draw_lifted_cue(context, palette, origin, lifted.rect),
            None => Ok(()),
        }
    }

    /// The accent ticks at the top-left and bottom-right of a lifted tile, or
    /// the console's brackets.
    fn draw_lift_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (arm, thickness, inset) = match self.style {
            BarStyle::Premium => (4.0, context.dpi_scale().device_pixel(), -3.0),
            BarStyle::Console => (10.0, 2.0, -3.0),
        };
        let outer = LogicalRect {
            left: bounds.left + inset,
            top: bounds.top + inset,
            right: bounds.right - inset,
            bottom: bounds.bottom - inset,
        };
        let corners = [
            (outer.left, outer.top, 1.0, 1.0),
            (outer.right, outer.bottom, -1.0, -1.0),
        ];
        for (x, y, across, down) in corners {
            let horizontal = LogicalRect {
                left: x.min(x + across * arm),
                top: y.min(y + down * thickness),
                right: x.max(x + across * arm),
                bottom: y.max(y + down * thickness),
            };
            let vertical = LogicalRect {
                left: x.min(x + across * thickness),
                top: y.min(y + down * arm),
                right: x.max(x + across * thickness),
                bottom: y.max(y + down * arm),
            };
            context.fill_rect(horizontal, palette.accent)?;
            context.fill_rect(vertical, palette.accent)?;
        }
        Ok(())
    }

    /// The flight layer: the tile flying home, drawn where it rests.
    pub(super) fn draw_flight(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let Some(flight) = &self.arrange.flight else {
            return Ok(());
        };
        self.draw_item(context, palette, &flight.item, flight.to, Target::Grid)
    }

    /// One tile of a reflow under way, of the open group's set or the page's,
    /// drawn where it lands.
    pub(super) fn draw_reflow_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        in_group: bool,
        slot: usize,
    ) -> Result<(), RenderError> {
        let Some(tile) = self.motion.reflow_tile(in_group, slot) else {
            return Ok(());
        };
        if let Some(index) = tile.group_tile {
            return self.draw_group_reflow_tile(context, palette, index, tile.to);
        }
        let Some(item) = self.spot_item(tile.item) else {
            return Ok(());
        };
        self.draw_item(context, palette, item, tile.to, tile.item.target())?;
        if self.arrange.editing && self.arrange.drag.is_none() {
            match tile.item.inner {
                Some(_) => self.draw_inner_marks(context, palette, item, tile.to)?,
                None => self.draw_edit_marks(context, palette, item, tile.to, tile.item.index)?,
            }
        }
        Ok(())
    }
}
