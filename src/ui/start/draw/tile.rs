//! One item: a tile's plate (pressed, held or at rest), its icon box, its
//! name (on a medium tile, two lines when one cannot hold it) and, wide, its
//! line, laid out per size; a group's plate and preview; a label, which has
//! no plate. A tile that cannot open, or whose action a policy turns off,
//! dims its icon and says why; a `config.ini` launcher's tile wears a small
//! lock. An app's
//! or a file's icon draws one pixel to one pixel once the device holds it,
//! and the tile shows its initial on a plate until then.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, StartTile, TileSize};
use crate::render::theme::{Palette, label_colour_on, object_colour};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use super::group::GroupExtras;
use crate::ui::controls::wrap;
use crate::ui::glyphs::glyph_set;
use crate::ui::copy::NOT_ADDED_SHORT;
use crate::ui::start::tile_badges::face_box;
use crate::ui::start::tiles::{plate_of, tile_line, tile_problem};
use crate::ui::start::{Start, Target};

/// A box at `(x, y)` in `tile`, `size` square.
pub(super) fn square(tile: LogicalRect, x: f32, y: f32, size: f32) -> LogicalRect {
    LogicalRect {
        left: tile.left + x,
        top: tile.top + y,
        right: tile.left + x + size,
        bottom: tile.top + y + size,
    }
}

/// The icon box of a tile of `size` in `tile`, where its badges' corner
/// sits too.
fn face_square(tile: LogicalRect, size: TileSize) -> LogicalRect {
    let (x, y, side) = face_box(size);
    square(tile, x, y, side)
}

/// A text line at `(x, y)` in `tile`, `width` wide and `height` tall.
pub(super) fn line(tile: LogicalRect, x: f32, y: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: tile.left + x,
        top: tile.top + y,
        right: tile.left + x + width,
        bottom: tile.top + y + height,
    }
}

impl Start {
    /// Draw `item` in `bounds`, as the control `target`; an empty group says
    /// to drag tiles into it in edit mode.
    pub(super) fn draw_item(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        target: Target,
    ) -> Result<(), RenderError> {
        let extras = GroupExtras {
            hint: self.arrange.editing,
            ..GroupExtras::default()
        };
        self.draw_item_with(context, palette, item, bounds, target, extras)
    }

    /// Draw `item` in `bounds`, as the control `target`, a group with
    /// `extras`.
    pub(super) fn draw_item_with(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        target: Target,
        extras: GroupExtras,
    ) -> Result<(), RenderError> {
        if let StartItem::Label(label) = item {
            self.draw_label(context, palette, label, bounds)?;
            if self.focus == Some(target) {
                self.draw_focus(context, palette, bounds, 6.0)?;
            }
            return Ok(());
        }
        if let StartItem::Panel(panel) = item {
            return self.draw_tab_panel(context, palette, panel, bounds, target);
        }
        let palette = self.plate_palette(palette, true);
        let size = plate_of(item);
        let console = self.style == BarStyle::Console;
        let shape = self.tile_shape(bounds, size);
        let pressed = self.pressed == Some(target);
        let rest = if console {
            palette.surface_raised
        } else {
            palette.plate_rest
        };
        let own = match item {
            StartItem::Tile(tile) => coloured_plate(tile, palette).map(|(plate, _)| plate),
            StartItem::Folder { .. } | StartItem::Label(_) | StartItem::Panel(_) => None,
        };
        let fill = if pressed {
            palette.plate_pressed
        } else {
            own.unwrap_or(rest)
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        if console {
            let hovered = self.hover == Some(target);
            let frame = if pressed || hovered {
                palette.stroke_strong
            } else {
                palette.stroke_subtle
            };
            context.outline_shape(&shape, frame)?;
        }
        if let StartItem::Tile(tile) = item {
            self.draw_running_plate(context, palette, tile, &shape, bounds)?;
        }
        match item {
            StartItem::Tile(tile) => self.draw_tile(context, palette, tile, bounds)?,
            StartItem::Folder { name, tiles, size: footprint, .. } => {
                self.draw_group(context, palette, (name, tiles), footprint.cells(), bounds, extras)?;
            }
            StartItem::Label(_) | StartItem::Panel(_) => {}
        }
        if self.focus == Some(target) {
            let radius = if size == TileSize::Small { 6.0 } else { 8.0 };
            self.draw_focus(context, palette, bounds, radius)?;
        }
        Ok(())
    }

    /// A tile's content, at its size.
    pub(super) fn draw_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let problem = tile_problem(tile, &self.statuses, &self.apps)
            .or_else(|| self.turned_off(tile))
            .or_else(|| self.tile_lacks(tile).map(|_| NOT_ADDED_SHORT));
        let name_color = match (problem, coloured_plate(tile, palette)) {
            (Some(_), _) => palette.text_disabled,
            (None, Some((_, ink))) => ink,
            (None, None) => palette.text_primary,
        };
        let alpha = if problem.is_some() { 0.4 } else { 1.0 };
        let label = tile.label.as_str();
        let filled = problem.is_none()
            && self.draw_filled_tile(context, palette, tile, bounds, name_color)?;
        let caption = |context: &mut RenderContext<'_>, text: &str, at: LogicalRect| {
            context.draw_text(
                text,
                TextStyle::Caption,
                at,
                name_color,
                TextAlignment::Center,
            )
        };
        match tile.size {
            _ if filled => {}
            TileSize::Small => {
                self.draw_face(context, palette, tile, face_square(bounds, tile.size), alpha)?;
            }
            TileSize::Medium if problem.is_some() => {
                self.draw_face(
                    context,
                    palette,
                    tile,
                    square(bounds, 28.0, 12.0, 32.0),
                    alpha,
                )?;
                caption(context, label, line(bounds, 6.0, 46.0, 76.0, 16.0))?;
                let status = self.styled(problem.map_or("", |problem| self.text(problem)));
                context.draw_text(
                    &status,
                    TextStyle::Label,
                    line(bounds, 6.0, 62.0, 76.0, 14.0),
                    palette.text_tertiary,
                    TextAlignment::Center,
                )?;
            }
            TileSize::Medium => {
                let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
                let lines = wrap(&measure, label, 76.0);
                match lines.split_first() {
                    // A name one line cannot hold takes the problem layout's two
                    // lines, clear of the running lane; past two it ends trimmed.
                    Some((first, rest)) if !rest.is_empty() => {
                        self.draw_face(context, palette, tile, square(bounds, 28.0, 12.0, 32.0), alpha)?;
                        caption(context, first, line(bounds, 6.0, 46.0, 76.0, 16.0))?;
                        caption(context, &rest.join(" "), line(bounds, 6.0, 62.0, 76.0, 16.0))?;
                    }
                    _ => {
                        self.draw_face(context, palette, tile, face_square(bounds, tile.size), alpha)?;
                        caption(context, label, line(bounds, 6.0, 58.0, 76.0, 16.0))?;
                    }
                }
            }
            TileSize::Wide => {
                self.draw_face(context, palette, tile, face_square(bounds, tile.size), alpha)?;
                context.draw_text(
                    label,
                    TextStyle::BodyStrong,
                    line(bounds, 60.0, 16.0, 112.0, 20.0),
                    name_color,
                    TextAlignment::Leading,
                )?;
            }
            TileSize::Large => {
                self.draw_face(context, palette, tile, face_square(bounds, tile.size), alpha)?;
                context.draw_text(
                    label,
                    TextStyle::BodyStrong,
                    line(bounds, 48.0, 18.0, 124.0, 20.0),
                    name_color,
                    TextAlignment::Leading,
                )?;
                self.draw_face(
                    context,
                    palette,
                    tile,
                    square(bounds, 68.0, 72.0, 48.0),
                    alpha,
                )?;
                if let Some(problem) = problem {
                    let status = self.styled(self.text(problem));
                    let status_line = line(bounds, 16.0, bounds.height() - 32.0, 152.0, 16.0);
                    context.draw_text(
                        &status,
                        TextStyle::Label,
                        status_line,
                        palette.text_tertiary,
                        TextAlignment::Center,
                    )?;
                }
            }
        }
        if tile.size == TileSize::Wide {
            let text_left = if filled { 84.0 } else { 60.0 };
            let subtitle = match problem {
                Some(problem) => self.text(problem).to_owned(),
                None => self
                    .running_line(tile)
                    .unwrap_or_else(|| self.tile_line(tile)),
            };
            context.draw_text(
                &subtitle,
                TextStyle::Caption,
                line(bounds, text_left, 38.0, 172.0 - text_left, 16.0),
                palette.text_secondary,
                TextAlignment::Leading,
            )?;
        }
        self.draw_routine_marks(context, palette, tile, bounds)?;
        if problem.is_none() {
            self.draw_running_marks(context, palette, tile, bounds)?;
        }
        if tile.locked {
            let lock = LogicalRect {
                left: bounds.left + 4.0,
                top: bounds.bottom - 16.0,
                right: bounds.left + 16.0,
                bottom: bounds.bottom - 4.0,
            };
            self.draw_mark_halo(context, palette, tile, lock)?;
            context.stroke_glyph(&glyph_set::LOCK, lock, palette.stroke_strong, self.finish())?;
        }
        Ok(())
    }

    /// The line under a wide tile's name: a quick command's or a routine's
    /// own, else what the tile opens.
    fn tile_line(&self, tile: &StartTile) -> String {
        tile.target
            .as_ref()
            .and_then(|target| self.runs.commands.find(target))
            .map_or_else(
                || tile_line(tile, self.catalog),
                |command| command.line.clone(),
            )
    }
}

/// A tile's own plate colour and the colour its label reads in, when it has
/// one a label can read on.
pub(super) fn coloured_plate(tile: &StartTile, palette: &Palette) -> Option<(Color, Color)> {
    let plate = tile.appearance.color.as_deref().and_then(object_colour)?;
    Some((plate, label_colour_on(plate, palette)?))
}
