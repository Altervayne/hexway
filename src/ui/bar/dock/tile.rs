//! What stands in the dock's row: an app's icon filling the tile when it has
//! a plate of its own, else standing smaller on a neutral plate, so a mixed
//! row keeps one outline. Hexway's own windows, a hive's letters, the "+N"
//! count and an app with no icon stand on the neutral plate too. A tile grown
//! under the pointer holds the same, as much larger: its icon from the largest
//! size once that is here, else from the one it rests at.

// -- Crate Imports --
use super::magnify::GROWN;
use super::metrics::{IconStep, dock_tile_shape, tile_growth};
use crate::render::theme::{Palette, object_colour};
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis, TextStyle,
};
use crate::ui::bar::hives::HiveFace;
use crate::ui::bar::window_list::{WindowSlot, draw_stand_in};
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::glyphs::{draw_module_logo, draw_own_logo, waits_for};
use crate::ui::start::icon_key;

/// How far a logo stands in from the tile's sides, of the tile's side.
const LOGO_INSET: f32 = 0.17;
/// A hive's outline hexagon, in the 48 DIP tile's own units: its corners'
/// box, its points' depth, its line and the line's strength.
const HIVE_BOX: (f32, f32, f32, f32) = (4.0, 7.0, 44.0, 41.0);
const HIVE_POINT: f32 = 10.0;
const HIVE_LINE: f32 = 2.5;
const HIVE_LINE_ALPHA: f32 = 0.75;
const HIVE_UNITS: f32 = 48.0;

/// The key of `slot`'s icon once it is here, when it has a plate of its own
/// and so fills its tile.
fn plated_icon(context: &RenderContext<'_>, slot: &WindowSlot, step: IconStep) -> Option<u64> {
    full_icon(context, slot, step).filter(|key| context.image_has_plate(*key))
}

/// The key of `slot`'s icon as large as its tile.
fn full_icon(context: &RenderContext<'_>, slot: &WindowSlot, step: IconStep) -> Option<u64> {
    slot.icon.as_ref().filter(|_| !slot.own).map(|of| icon_key(of, icon_pixels(context, step.icon())))
}

/// The key of `slot`'s icon at the largest size it grows to, once it is here.
fn largest_icon(context: &RenderContext<'_>, slot: &WindowSlot) -> Option<u64> {
    let key = icon_key(slot.icon.as_ref()?, icon_pixels(context, GROWN));
    context.holds_image(key).then_some(key)
}

fn icon_pixels(context: &RenderContext<'_>, side: f32) -> u32 {
    context.dpi_scale().logical_to_physical(side).max(1) as u32
}

/// The outline of what fills `tile`: the neutral plate's, or for a `slot` whose
/// icon has a plate of its own that plate's, rounded in every look.
pub(super) fn tile_outline(
    context: &RenderContext<'_>,
    slot: Option<&WindowSlot>,
    tile: LogicalRect,
    step: IconStep,
    console: bool,
) -> Shape {
    let plated = slot.is_some_and(|slot| plated_icon(context, slot, step).is_some());
    dock_tile_shape(tile, console && !plated)
}

fn faded(color: Color, opacity: f32) -> Color {
    color.with_alpha(color.alpha * opacity)
}

/// `tile` with `inset` of its side taken off all round.
fn inset_by(tile: LogicalRect, inset: f32) -> LogicalRect {
    LogicalRect { left: tile.left + inset, top: tile.top + inset, right: tile.right - inset, bottom: tile.bottom - inset }
}

/// The box a logo fills in `tile`.
pub(super) fn logo_box(tile: LogicalRect) -> LogicalRect {
    inset_by(tile, tile.width() * LOGO_INSET)
}

/// The neutral plate in `tile`: a gradient over the dock's ground with a
/// line of light along its top, or the console's flat control surface in a
/// frame.
pub(super) fn draw_neutral(
    context: &mut RenderContext<'_>,
    tile: LogicalRect,
    opacity: f32,
    (palette, console): (&Palette, bool),
) -> Result<(), RenderError> {
    let shape = dock_tile_shape(tile, console);
    let (top, bottom) = match (console, palette.is_light()) {
        (true, _) => (palette.surface_control, palette.surface_control),
        (false, true) => (palette.surface_raised, palette.surface_control),
        (false, false) => (palette.stroke_strong, palette.surface_control),
    };
    context.fill_shape(&shape, Fill::VerticalGradient { top: faded(top, opacity), bottom: faded(bottom, opacity) })?;
    let frame = if console { palette.stroke_strong } else { palette.stroke_subtle };
    context.outline_shape(&shape, faded(frame, opacity))
}

/// The app of `slot` in `tile`, at `opacity`.
pub(super) fn draw_app(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    tile: LogicalRect,
    step: IconStep,
    opacity: f32,
    (palette, console): (&Palette, bool),
) -> Result<(), RenderError> {
    let (key, grown) = (full_icon(context, slot, step), tile_growth(tile, step));
    if let Some(key) = plated_icon(context, slot, step) {
        let shape = dock_tile_shape(tile, false);
        let filled = match grown {
            1.0 => context.fill_shape_with_image(&shape, key, opacity)?,
            _ => context.fill_shape_with_image_stretched(&shape, largest_icon(context, slot).unwrap_or(key), opacity)?,
        };
        if filled {
            return Ok(());
        }
    }
    draw_neutral(context, tile, opacity, (palette, console))?;
    if slot.own {
        let logo = logo_box(tile);
        return match slot.own_logo {
            Some(module) => draw_module_logo(context, logo, module, &palette.logo, opacity),
            None => draw_own_logo(context, logo, &palette.logo, opacity),
        };
    }
    let standing = inset_by(tile, (tile.width() - step.standing_icon() * grown) / 2.0);
    if let (Some(of), Some(key)) = (&slot.icon, key) {
        // Which of the two sizes shows is known once the larger one is here.
        if !context.holds_image(key) {
            if waits_for(context, key, standing) {
                return Ok(());
            }
        } else {
            let small = icon_key(of, icon_pixels(context, step.standing_icon()));
            let drawn = match grown {
                1.0 => context.draw_image(small, standing, opacity)?,
                _ => context.draw_image_stretched(largest_icon(context, slot).unwrap_or(small), standing, opacity)?,
            };
            if drawn || waits_for(context, small, standing) {
                return Ok(());
            }
        }
    }
    draw_stand_in(context, slot, (standing, grown), (TextStyle::BodyStrong, faded(palette.text_primary, opacity)))
}

/// A hive in `tile`: its letters or its own glyph in an outline hexagon, in
/// its colour when it has one, or its own picture as an app's.
pub(super) fn draw_hive(
    context: &mut RenderContext<'_>,
    (slot, face): (&WindowSlot, &HiveFace),
    tile: LogicalRect,
    step: IconStep,
    (palette, console): (&Palette, bool),
) -> Result<(), RenderError> {
    if slot.icon.is_some() {
        return draw_app(context, slot, tile, step, 1.0, (palette, console));
    }
    draw_neutral(context, tile, 1.0, (palette, console))?;
    let unit = tile.width() / HIVE_UNITS;
    let (left, top, right, bottom) = HIVE_BOX;
    let hexagon = Shape::Hexagon {
        bounds: LogicalRect {
            left: tile.left + left * unit,
            top: tile.top + top * unit,
            right: tile.left + right * unit,
            bottom: tile.top + bottom * unit,
        },
        point_depth: HIVE_POINT * unit,
        axis: ShapeAxis::Horizontal,
    };
    let line = match face.color.as_deref().and_then(object_colour) {
        Some(colour) => colour,
        None => palette.text_primary.with_alpha(HIVE_LINE_ALPHA),
    };
    context.stroke_shape(&hexagon, HIVE_LINE * unit, line)?;
    if let Some(glyph) = face.glyph.as_deref().and_then(glyph_for_token) {
        let finish = if console { GlyphFinish::Square } else { GlyphFinish::Round };
        return context.stroke_glyph(glyph, inset_by(tile, tile.width() / 3.0), palette.text_primary, finish);
    }
    context.draw_text_grown(&face.monogram, TextStyle::CaptionStrong, (tile, tile_growth(tile, step)), palette.text_primary)
}
