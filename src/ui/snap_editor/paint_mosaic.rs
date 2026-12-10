//! A pixelated region, painted: each block of the still's grid inside the
//! region filled with the average of the pixels under it. Over a still the
//! pixels are the still's own; over a recording they are the frame shown,
//! decoded at the view's size and drawn over the whole picture, so the
//! cells keep the still's grid and size and change with every frame.

// -- Crate Imports --
use super::paint::BaseStill;
use crate::render::{Color, Error as RenderError, LogicalRect, RenderContext};
use crate::screen_tools::{StillRect, scaled_blocks};

/// Paint the region `bounds` in blocks of `block` still pixels, averaging
/// `base`'s pixels, which are `pixels` large: the still's size, or a video
/// frame's drawn over it. A block reaches a device pixel (`thin`) into the
/// next, which the next paints over, so no seam shows between blocks at a
/// zoom that cuts through a pixel; the last of a row or column stops at the
/// region's edge.
pub(super) fn paint_mosaic(
    scope: &mut RenderContext<'_>,
    (base, pixels): (BaseStill<'_>, (u32, u32)),
    (bounds, block): (StillRect, u32),
    thin: f32,
) -> Result<(), RenderError> {
    let (limit_right, limit_bottom) = (bounds.right.ceil().min(base.size.0 as f32), bounds.bottom.ceil().min(base.size.1 as f32));
    for cell in scaled_blocks(base.bgra, pixels, base.size, bounds, block) {
        if cell.bgra[3] == 0 {
            continue;
        }
        let alpha = f32::from(cell.bgra[3]) / 255.0;
        let straight = |channel: u8| (f32::from(channel) / 255.0 / alpha).min(1.0);
        let colour = Color { red: straight(cell.bgra[2]), green: straight(cell.bgra[1]), blue: straight(cell.bgra[0]), alpha };
        let area = LogicalRect {
            left: cell.left as f32,
            top: cell.top as f32,
            right: (cell.right as f32 + thin).min(limit_right),
            bottom: (cell.bottom as f32 + thin).min(limit_bottom),
        };
        scope.fill_rectangle(area, colour)?;
    }
    Ok(())
}
