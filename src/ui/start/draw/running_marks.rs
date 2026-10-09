//! A running app's tile marks: a short pill under the icon while the app has a
//! window on this desktop, the neutral active line in its place while that
//! window is the active one, and, while a window of it wants attention, the
//! held accent plate under the tile's content with the pip in its corner. A
//! wide tile's line says which window: the one in use, the only one, or how
//! many there are. Nothing here moves.

// -- Crate Imports --
use crate::config::{StartTile, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::start::start_copy::RUNNING_WINDOWS;
use crate::ui::start::{Start, StartWindow};

/// Where the marks sit on each size: the pill's centre and top, in tile DIPs.
fn mark_center(size: TileSize, width: f32) -> (f32, f32) {
    match size {
        TileSize::Small => (width / 2.0, 33.0),
        TileSize::Medium => (width / 2.0, 81.0),
        TileSize::Wide => (32.0, 52.0),
        TileSize::Large => (28.0, 44.0),
    }
}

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

    /// The held attention plate, under a tile's content.
    pub(super) fn draw_running_plate(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        shape: &Shape,
    ) -> Result<(), RenderError> {
        if self.windows_of(tile).iter().any(|window| window.attention) {
            context.fill_shape(shape, Fill::Solid(palette.accent_open))?;
        }
        Ok(())
    }

    /// The running pill or the active line, and the attention pip.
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
        let active = windows.iter().any(|window| window.active);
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
        context.fill_shape(&shape, Fill::Solid(color))?;
        if windows.iter().any(|window| window.attention) {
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
            context.fill_shape(&pip, Fill::Solid(palette.accent))?;
        }
        Ok(())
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
