//! A session's art in its box: the player's picture, decoded for the box's
//! exact pixel size and framed (rounded on premium, chamfered on console)
//! with a hairline inside its edge so a dark cover never melts into a dark
//! plate; else the player's own icon on a plate of the same shape; else two
//! offset hexagon outlines. Until the picture for the box's size arrives, the
//! plate and icon show: old pixels are never stretched.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::start::icon_key;
use crate::ui::status::MediaShown;

/// The key a session's art decoded for a `pixels` square box is kept under:
/// FNV-1a over the art's own key and the size.
pub fn art_key(art: u64, pixels: u32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in b"r".iter().copied().chain(art.to_le_bytes()).chain(pixels.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The device pixels a square art box of `side` DIPs takes.
pub(in crate::ui) fn art_pixels(context: &RenderContext<'_>, side: f32) -> u32 {
    context.dpi_scale().logical_to_physical(side).max(1) as u32
}

/// The frame a box of `side` takes.
pub(in crate::ui) fn art_frame(bounds: LogicalRect, console: bool) -> Shape {
    let cut = (bounds.width() / 7.0).round();
    if console {
        Shape::Chamfer { bounds, cut }
    } else {
        Shape::RoundedRect { bounds, radius: cut }
    }
}

/// Draw `shown`'s art in `bounds`.
pub(in crate::ui) fn draw_art(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    shown: Option<&MediaShown>,
    palette: &Palette,
    console: bool,
) -> Result<(), RenderError> {
    let frame = art_frame(bounds, console);
    let side = bounds.width();
    if let Some(art) = shown.and_then(|shown| shown.art) {
        let key = art_key(art, art_pixels(context, side));
        if context.fill_shape_with_image(&frame, key, 1.0)? {
            return context.outline_shape(&frame, palette.stroke_subtle);
        }
    }
    if let Some(icon) = shown.and_then(|shown| shown.icon.as_ref()) {
        context.fill_shape(&frame, Fill::Solid(palette.surface_control))?;
        let icon_side = if side <= 32.0 { 16.0 } else { (side / 2.0).round() };
        let inset = (side - icon_side) / 2.0;
        let icon_box = LogicalRect {
            left: bounds.left + inset,
            top: bounds.top + inset,
            right: bounds.right - inset,
            bottom: bounds.bottom - inset,
        };
        let pixels = art_pixels(context, icon_side);
        if context.draw_image(icon_key(icon, pixels), icon_box, 1.0)? {
            return Ok(());
        }
    }
    draw_idle_art(context, bounds, palette)
}

/// Two offset hexagon outlines: a session with neither art nor an icon.
fn draw_idle_art(context: &mut RenderContext<'_>, bounds: LogicalRect, palette: &Palette) -> Result<(), RenderError> {
    let side = bounds.width();
    let hexagon = |left: f32, top: f32| Shape::Hexagon {
        bounds: LogicalRect {
            left,
            top,
            right: left + side * 0.6,
            bottom: top + side * 0.52,
        },
        point_depth: side * 0.15,
        axis: ShapeAxis::Horizontal,
    };
    context.outline_shape(&hexagon(bounds.left + side * 0.1, bounds.top + side * 0.12), palette.text_tertiary)?;
    context.outline_shape(&hexagon(bounds.left + side * 0.3, bounds.top + side * 0.36), palette.text_tertiary)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::art_key;

    #[test]
    fn each_art_and_size_has_its_own_key() {
        assert_eq!(art_key(7, 28), art_key(7, 28));
        assert_ne!(art_key(7, 28), art_key(7, 35));
        assert_ne!(art_key(7, 28), art_key(8, 28));
    }
}
