//! An app's badges on its window button: the progress lane in place of the
//! running marks, the overlay icon in the icon's lane-side end corner (half
//! seen on a window that stopped responding), and on the overflow tile an
//! accent disc while an app inside it has an overlay. Where each sits is
//! decided in `badges`. Hives carry no badge.

// -- Crate Imports --
use super::WindowSlot;
use super::badge_draw::{LaneLook, draw_lane, draw_overlay, overlay_opacity};
use super::badges::{overflow_disc, slot_corner, slot_lane};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::bar::spec::BarLook;

/// The slot's progress lane, when it shows progress. Returns whether it drew
/// one, so the running marks stand down.
pub(super) fn draw_slot_lane(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    plate: LogicalRect,
    labelled: bool,
    look: &BarLook<'_>,
) -> Result<bool, RenderError> {
    let Some(progress) = slot.badge.progress else {
        return Ok(false);
    };
    let track = slot_lane(plate, look.spec.edge, look.spec.is_wide(), labelled, context.dpi_scale());
    let lane = LaneLook { still: look.badges.still, step: look.badges.step, active: slot.active };
    draw_lane(context, track, progress, lane, look.palette)?;
    Ok(true)
}

/// The slot's overlay icon in its corner.
pub(super) fn draw_slot_overlay(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    plate: LogicalRect,
    labelled: bool,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let Some(overlay) = look.badges.overlay_of(slot.badge) else {
        return Ok(());
    };
    let corner = slot_corner(plate, look.spec.edge, look.spec.is_wide(), labelled, context.dpi_scale());
    draw_overlay(context, overlay, corner, overlay_opacity(slot.hung))
}

/// The overflow tile's disc.
pub(super) fn draw_overflow_disc(context: &mut RenderContext<'_>, plate: LogicalRect, look: &BarLook<'_>) -> Result<(), RenderError> {
    let bounds = overflow_disc(plate, look.spec.edge, context.dpi_scale());
    let disc = Shape::RoundedRect { bounds, radius: bounds.width() / 2.0 };
    context.fill_shape(&disc, Fill::Solid(look.palette.accent))
}
