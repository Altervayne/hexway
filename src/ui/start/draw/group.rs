//! A group tile at any footprint, by the one layout rule (`group_layout`):
//! the mark that tells it from a tile at rest (premium, the plate's
//! hairline; console, ticks on its two square corners), its tiles' icons as
//! a preview with "+N" in the last slot when they outnumber the slots, its
//! name and, from four cells wide by two high, its count. An empty group in
//! edit mode says to drag tiles into it; a group a release would add to shows
//! where the tile goes as a slot outlined in the accent.

// -- Crate Imports --
use super::tile::{line, square};
use crate::config::{BarStyle, StartTile};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::wrap;
use crate::ui::start::group_layout::{
    COUNT_HEIGHT, COUNT_INSET, COUNT_TOP, GroupLayout, GroupShape, GroupSlot, SlotHolds, group_layout,
    shelf_slots, slot_holds,
};
use crate::ui::start::icons::tile_icon;
use crate::ui::start::start_copy::{DRAG_TILES_HERE, FOLDER_APPS};
use crate::ui::start::tiles::tile_glyph;
use crate::ui::start::Start;

/// The group mark's ticks on console: their arms, and how far in they sit.
const TICK_ARM: f32 = 6.0;
const TICK_INSET: f32 = 3.0;

/// What a group shows beyond its tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::start) struct GroupExtras {
    /// The slot a released tile would take, outlined in the accent.
    pub(in crate::ui::start) slot_ghost: bool,
    /// The empty group's line, in edit mode.
    pub(in crate::ui::start) hint: bool,
}

impl Start {
    /// The group's content in `bounds`, at `footprint` cells; its plate is
    /// drawn already.
    pub(in crate::ui::start) fn draw_group(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (name, tiles): (&str, &[StartTile]),
        footprint: (u32, u32),
        bounds: LogicalRect,
        extras: GroupExtras,
    ) -> Result<(), RenderError> {
        self.draw_group_mark(context, palette, bounds, footprint)?;
        let layout = group_layout(footprint.0, footprint.1);
        let count = self.catalog.count(FOLDER_APPS, tiles.len(), []);
        let count_width = context.measure_text(&count, TextStyle::Caption).width.ceil();
        let name_width = context.measure_text(name, TextStyle::BodyStrong).width;
        let slots = match layout.shape {
            GroupShape::Shelf => shelf_slots(&layout, name_width),
            _ => layout.slots.clone(),
        };
        for (index, slot) in slots.iter().enumerate() {
            let cell = square(bounds, slot.x, slot.y, slot.side);
            match slot_holds(slots.len(), tiles.len(), index) {
                SlotHolds::Tile(tile) => {
                    let face = tile_icon(&tiles[tile], &self.apps);
                    self.draw_icon(context, palette, tile_glyph(&tiles[tile]), cell, 1.0, face.as_ref())?;
                }
                SlotHolds::More(more) => self.draw_more_chip(context, palette, cell, more)?,
                SlotHolds::Empty if extras.slot_ghost && index == tiles.len() => {
                    let shape = self.icon_plate(cell);
                    context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
                    context.outline_shape(&shape, palette.accent)?;
                }
                SlotHolds::Empty => {}
            }
        }
        self.draw_group_words(context, palette, &layout, bounds, (name, &count, count_width))?;
        if tiles.is_empty() && extras.hint && footprint.0 >= 2 && footprint.1 >= 2 {
            self.draw_group_hint(context, palette, &layout, bounds)?;
        }
        Ok(())
    }

    /// The name and the count on the header line.
    fn draw_group_words(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        layout: &GroupLayout,
        bounds: LogicalRect,
        (name, count, count_width): (&str, &str, f32),
    ) -> Result<(), RenderError> {
        let Some(place) = layout.name else {
            return Ok(());
        };
        let mut width = place.width;
        if layout.count {
            width = width.min(layout.width - COUNT_INSET - count_width - 8.0 - place.x);
            let count_box = line(bounds, 0.0, COUNT_TOP, layout.width - COUNT_INSET, COUNT_HEIGHT);
            context.draw_text(count, TextStyle::Caption, count_box, palette.text_tertiary, TextAlignment::Trailing)?;
        }
        let (style, alignment) = match place.header {
            true => (TextStyle::BodyStrong, TextAlignment::Leading),
            false => (TextStyle::Caption, TextAlignment::Center),
        };
        let name_box = line(bounds, place.x, place.y, width.max(0.0), place.height);
        context.draw_text(name, style, name_box, palette.text_primary, alignment)
    }

    /// An empty group's "Drag tiles here", wrapped and centred in its body.
    fn draw_group_hint(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        layout: &GroupLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let words = self.text(DRAG_TILES_HERE);
        let room = layout.width - 12.0;
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let lines = wrap(&measure, words, room);
        let middle = match layout.shape {
            GroupShape::Medium => (layout.height - 24.0) / 2.0,
            _ => (layout.height + 32.0) / 2.0,
        };
        let top = (middle - lines.len() as f32 * 8.0).round();
        for (index, text) in lines.iter().enumerate() {
            let at = line(bounds, 6.0, top + index as f32 * 16.0, room, 16.0);
            context.draw_text(text, TextStyle::Caption, at, palette.text_tertiary, TextAlignment::Center)?;
        }
        Ok(())
    }

    /// The group mark at rest: premium, the plate's hairline (tiles have
    /// none); console, whose tiles wear that frame, ticks on the square
    /// corners.
    fn draw_group_mark(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        footprint: (u32, u32),
    ) -> Result<(), RenderError> {
        if self.style == BarStyle::Premium {
            let shape = self.tile_shape(bounds, crate::ui::start::tiles::plate_size(footprint, None));
            return context.outline_shape(&shape, palette.stroke_subtle);
        }
        let pixel = context.dpi_scale().device_pixel();
        let right = bounds.right - TICK_INSET;
        let bottom = bounds.bottom - TICK_INSET;
        let top = bounds.top + TICK_INSET;
        let left = bounds.left + TICK_INSET;
        let ticks = [
            (right - TICK_ARM, top, right, top + pixel),
            (right - pixel, top, right, top + TICK_ARM),
            (left, bottom - pixel, left + TICK_ARM, bottom),
            (left, bottom - TICK_ARM, left + pixel, bottom),
        ];
        for (left, top, right, bottom) in ticks {
            context.fill_rect(LogicalRect { left, top, right, bottom }, palette.stroke_strong)?;
        }
        Ok(())
    }

    /// The "+N" chip in a slot.
    fn draw_more_chip(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: LogicalRect,
        more: usize,
    ) -> Result<(), RenderError> {
        let chip = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: cell, radius: 4.0 },
            BarStyle::Console => Shape::Chamfer { bounds: cell, cut: 4.0 },
        };
        context.fill_shape(&chip, Fill::Solid(palette.plate_hover))?;
        // Centred on the chip and never cut: a mini group's chip is narrower
        // than its count.
        let words = format!("+{more}");
        let width = (context.measure_text(&words, TextStyle::Label).width + 2.0).ceil().max(cell.width());
        let centre = (cell.left + cell.right) / 2.0;
        let room = LogicalRect {
            left: centre - width / 2.0,
            right: centre + width / 2.0,
            ..cell
        };
        context.draw_text(&words, TextStyle::Label, room, palette.text_secondary, TextAlignment::Center)
    }
}

/// The slots of a group, for icon requests: its layout's, a shelf's measured
/// from no name at all, which asks for the most it can show.
pub(in crate::ui::start) fn requested_slots(footprint: (u32, u32)) -> Vec<GroupSlot> {
    let layout = group_layout(footprint.0, footprint.1);
    match layout.shape {
        GroupShape::Shelf => shelf_slots(&layout, 0.0),
        _ => layout.slots,
    }
}
