//! A running app's tile marks: a short pill under the icon while the app has a
//! window on this desktop, the neutral active line in its place while that
//! window is the active one, and, while a window of it wants attention, the
//! pip in its corner. Its app's badges draw as on the bar: progress in the
//! lane in the pill's place, the overlay icon at the icon's corner, and the
//! plate of the call its windows make under the tile's content. A wide
//! tile's line says which window: the one in use, the only one, or how many
//! there are.

// -- Crate Imports --
use crate::config::{StartTile, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::bar::{CallPlate, LaneLook, call_fill, call_plate, draw_call_plate, draw_lane, draw_overlay};
use crate::ui::start::start_copy::RUNNING_WINDOWS;
use crate::ui::start::tile_badges::{glow_side, mark_center, tile_corner, tile_lane};
use crate::ui::start::{Start, StartWindow};

impl Start {
    /// The windows of the app a tile opens.
    fn windows_of(&self, tile: &StartTile) -> Vec<&StartWindow> {
        let Some(target) = &tile.target else {
            return Vec::new();
        };
        self.windows
            .iter()
            .filter(|window| window.targets.contains(target))
            .collect()
    }

    /// The plate of the call a tile's windows make, held still under its
    /// content in `bounds`.
    pub(super) fn draw_running_plate(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        shape: &Shape,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(call) = self.tile_badge(tile).call else {
            return Ok(());
        };
        let console = self.style == crate::config::BarStyle::Console;
        let toward = glow_side(tile.size, bounds);
        let plate = call_plate(call.kind, palette, console, toward);
        let plate = match self.glass_under(palette) {
            Some(glass) => CallPlate { fill: call_fill(call.kind, call.kind.shares(&glass.calls), toward), ..plate },
            None => plate,
        };
        draw_call_plate(context, shape, plate)
    }

    /// A tile's progress lane in the pill's place, when its app shows
    /// progress: returns whether it drew.
    fn draw_tile_lane(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
        active: bool,
    ) -> Result<bool, RenderError> {
        let Some(progress) = self.tile_badge(tile).progress else {
            return Ok(false);
        };
        let track = tile_lane(tile.size, bounds, context.dpi_scale());
        self.draw_mark_halo(context, palette, tile, track.rect)?;
        let look = LaneLook { still: self.tile_badges_still(), step: self.tile_badges.step, active };
        draw_lane(context, track, progress, look, palette)?;
        Ok(true)
    }

    /// The lane or else the running pill or the active line, the overlay,
    /// and the attention pip, in the bar's order.
    pub(super) fn draw_running_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let windows = self.windows_of(tile);
        if windows.is_empty() {
            return Ok(());
        }
        let scale = context.dpi_scale();
        self.tile_badges.scale.set(Some(scale));
        let active = windows.iter().any(|window| window.active);
        if !self.draw_tile_lane(context, palette, tile, bounds, active)? {
            self.draw_running_pill(context, palette, tile, bounds, active)?;
        }
        if let Some(overlay) = self.tile_badge(tile).overlay {
            let corner = tile_corner(tile.size, bounds, tile_lane(tile.size, bounds, scale), scale);
            draw_overlay(context, overlay, corner, 1.0)?;
        }
        self.draw_attention_pip(context, palette, tile, bounds, &windows)
    }

    /// The running pill, or the active line while the app's window is the
    /// active one.
    fn draw_running_pill(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
        active: bool,
    ) -> Result<(), RenderError> {
        let (center, top) = mark_center(tile.size, bounds.width());
        let length = if active { 18.0 } else { 6.0 };
        let mark = LogicalRect {
            left: bounds.left + center - length / 2.0,
            top: bounds.top + top,
            right: bounds.left + center + length / 2.0,
            bottom: bounds.top + top + 3.0,
        };
        let color = if active {
            palette.active_line
        } else {
            palette.text_tertiary
        };
        let shape = match self.style {
            crate::config::BarStyle::Console => Shape::Hexagon {
                bounds: mark,
                point_depth: (length / 4.0).min(1.5),
                axis: ShapeAxis::Horizontal,
            },
            crate::config::BarStyle::Premium => Shape::RoundedRect {
                bounds: mark,
                radius: 1.5,
            },
        };
        self.draw_mark_halo(context, palette, tile, mark)?;
        context.fill_shape(&shape, Fill::Solid(color))
    }

    /// The attention pip in the tile's top-left corner, while a window of it
    /// wants attention.
    fn draw_attention_pip(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
        windows: &[&StartWindow],
    ) -> Result<(), RenderError> {
        if !windows.iter().any(|window| window.attention) {
            return Ok(());
        }
        let inset = if tile.size == TileSize::Small {
            2.0
        } else {
            4.0
        };
        let pip = Shape::Hexagon {
            bounds: LogicalRect {
                left: bounds.left + inset,
                top: bounds.top + inset,
                right: bounds.left + inset + 10.0,
                bottom: bounds.top + inset + 9.0,
            },
            point_depth: 2.5,
            axis: ShapeAxis::Horizontal,
        };
        context.fill_shape(&pip, Fill::Solid(palette.accent))
    }

    /// A wide tile's line while its app runs: the active window's title, the
    /// only window's, or how many windows it has.
    pub(super) fn running_line(&self, tile: &StartTile) -> Option<String> {
        let windows = self.windows_of(tile);
        if let Some(active) = windows.iter().find(|window| window.active) {
            return Some(active.title.clone());
        }
        match windows.as_slice() {
            [] => None,
            [only] => Some(only.title.clone()),
            many => Some(self.catalog.count(RUNNING_WINDOWS, many.len(), [])),
        }
    }
}
