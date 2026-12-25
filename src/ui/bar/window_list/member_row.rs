//! A hive member's row under its hive on a Wide bar: the member's icon at the
//! icon column, its title, the hive's rail down the group, and for a closed
//! member its icon dimmed and "Not open", or under the pointer "Open" with a
//! line under it. An open member's window shows its overlay icon at 12 on
//! its icon's corner, half seen while the window stopped responding, and its
//! progress in a lane under its title, and the plate of the call it makes,
//! as a window row under an app holds it.

// -- Crate Imports --
use super::badge_draw::{LaneLook, child_overlay, draw_lane, draw_overlay};
use super::badges::{corner_rect, member_lane};
use super::button::pressed_only;
use super::tree::draw_row_call;
use super::{MemberRow, WindowChild};
use crate::config::DockEdge;
use crate::render::theme::{object_colour, object_tint};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::draw_plates;
use crate::ui::bar::spec::BarLook;
use crate::ui::copy::{HIVE_MEMBER_NOT_OPEN, HIVE_MEMBER_OPEN};
use crate::ui::start::icon_key;
use crate::ui::widget::WidgetState;

/// The icon's side and where it starts, the title's start, and the rail.
const ICON: f32 = 16.0;
const ICON_LEFT: f32 = 28.0;
const TITLE_LEFT: f32 = 52.0;
const RAIL: f32 = 3.0;
/// How far in from the rail the state words end.
const WORDS_END: f32 = 12.0;
/// The overlay's side on the member's icon.
const MEMBER_OVERLAY: f32 = 12.0;

/// Draw a member's row in `element`'s rect.
pub(super) fn draw_member_row(
    context: &mut RenderContext<'_>,
    (element, container): (&PlacedElement, ContainerKind),
    look: &BarLook<'_>,
    (child, member): (&WindowChild, &MemberRow),
    state: WidgetState,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let row = element.visual;
    let held = WidgetState {
        open: child.active && child.badge.call.is_none(),
        ..pressed_only(state)
    };
    draw_plates(context, element, container, look.beside_call(held, child.badge.call.is_some()), look)?;
    draw_row_call(context, (element, container), look, child.badge.call)?;
    let rail = LogicalRect {
        left: row.right - RAIL,
        ..row
    };
    let tint = member.color.as_deref().and_then(object_colour).map_or(palette.stroke_strong, object_tint);
    context.fill_rect(rail, tint)?;
    let open = child.window.is_some();
    let alpha = if open { 1.0 } else { 0.5 };
    let middle = (row.top + row.bottom) / 2.0;
    let icon = LogicalRect {
        left: row.left + ICON_LEFT,
        top: (middle - ICON / 2.0).round(),
        right: row.left + ICON_LEFT + ICON,
        bottom: (middle - ICON / 2.0).round() + ICON,
    };
    let drawn = match &member.icon {
        Some(of) => {
            let pixels = context.dpi_scale().logical_to_physical(ICON).max(1) as u32;
            context.draw_image(icon_key(of, pixels), icon, alpha)?
        }
        None => false,
    };
    if !drawn {
        let plate = Shape::RoundedRect {
            bounds: icon,
            radius: 4.0,
        };
        let fill = palette.surface_control;
        context.fill_shape(&plate, Fill::Solid(fill.with_alpha(fill.alpha * alpha)))?;
        let ink = palette.text_secondary;
        let initial = member.initial.to_string();
        context.draw_text(&initial, TextStyle::Label, icon, ink.with_alpha(ink.alpha * alpha), TextAlignment::Center)?;
    }
    if open {
        draw_member_badges(context, row, icon, child, look)?;
    }
    let words_right = rail.left - WORDS_END;
    let state_words = (!open).then(|| match state.hovered {
        true => (look.catalog.text(HIVE_MEMBER_OPEN), palette.text_primary),
        false => (look.catalog.text(HIVE_MEMBER_NOT_OPEN), palette.text_tertiary),
    });
    let words_width = state_words
        .map(|(words, _)| context.measure_text(words, TextStyle::Caption).width.ceil())
        .unwrap_or(0.0);
    let title = LogicalRect {
        left: row.left + TITLE_LEFT,
        right: words_right - words_width - 8.0,
        ..row
    };
    let ink = if open { palette.text_primary } else { palette.text_secondary };
    context.draw_text(&child.title, TextStyle::Caption, title, ink, TextAlignment::Leading)?;
    let Some((words, ink)) = state_words else {
        return Ok(());
    };
    let words_box = LogicalRect {
        left: words_right - words_width,
        right: words_right,
        ..row
    };
    context.draw_text(words, TextStyle::Caption, words_box, ink, TextAlignment::Trailing)?;
    if state.hovered {
        let pixel = context.dpi_scale().device_pixel();
        let under = LogicalRect {
            top: middle + 8.0,
            bottom: middle + 8.0 + pixel,
            ..words_box
        };
        context.fill_rect(under, palette.text_primary)?;
    }
    Ok(())
}

/// An open member's progress under its title and its overlay on its icon.
fn draw_member_badges(
    context: &mut RenderContext<'_>,
    row: LogicalRect,
    icon: LogicalRect,
    child: &WindowChild,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    if let Some(progress) = child.badge.progress {
        let lane = LaneLook { still: look.badges.still, step: look.badges.step, active: child.active };
        draw_lane(context, member_lane(row, scale), progress, lane, look.palette)?;
    }
    match child_overlay(child, look.badges) {
        Some((overlay, opacity)) => draw_overlay(context, overlay, corner_rect(row, DockEdge::Bottom, icon, MEMBER_OVERLAY, scale), opacity),
        None => Ok(()),
    }
}
