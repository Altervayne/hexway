//! Drawing one window button: the held plate of the active window or of one
//! that wants attention, the pressed plate, the app's icon one pixel to one
//! pixel (its initial on a plate until the icon arrives), the title on a
//! labelled button or a Wide bar's row, the running marks in the lane, and the
//! attention pip. The overflow tile is a rest plate with "+N"; a Wide bar's
//! rows under an app are drawn in `tree`. The active line and the attention
//! pulse are compositor layers, drawn elsewhere.

// -- Crate Imports --
use super::marks::{icon_rect, indicator_rects, pip_rect};
use super::tree::draw_child;
use super::{WindowChild, WindowSlot};
use crate::config::Detail;
use crate::render::theme::Palette;
use crate::render::theme::{object_colour, object_tint};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::bar::hives::{draw_hive_button, tab_rect};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::{draw_open_ticks, draw_plates, plate_shape};
use crate::ui::bar::spec::BarLook;
use crate::ui::start::icon_key;
use crate::ui::widget::WidgetState;

/// What a button shows.
pub(in crate::ui::bar) enum ButtonContent<'content> {
    Slot {
        slot: &'content WindowSlot,
        /// A title shows beside the icon.
        labelled: bool,
    },
    /// A slot that went away while the pointer was over the list.
    Placeholder,
    Overflow {
        count: usize,
        attention: bool,
    },
    /// A row under an app's row on a Wide bar.
    Child(&'content WindowChild),
}

/// Draw one button in `element`'s rect.
pub(in crate::ui::bar) fn draw_window_button(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    container: ContainerKind,
    look: &BarLook<'_>,
    content: ButtonContent<'_>,
    state: WidgetState,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let plate = element.visual;
    let shape = plate_shape(element, container, look);
    match content {
        ButtonContent::Placeholder => Ok(()),
        ButtonContent::Overflow { count, attention } => {
            context.fill_shape(&shape, Fill::Solid(palette.plate_rest))?;
            if look.spec.is_console() {
                context.outline_shape(&shape, palette.stroke_subtle)?;
            }
            draw_plates(context, element, container, pressed_only(state), look)?;
            if attention {
                draw_attention(context, &shape, plate, look)?;
            }
            let style = if plate.height().min(plate.width()) >= 32.0 {
                TextStyle::BarValue
            } else {
                TextStyle::CaptionStrong
            };
            let text = format!("+{}", count.min(99));
            context.draw_text(
                &text,
                style,
                plate,
                palette.text_secondary,
                TextAlignment::Center,
            )
        }
        ButtonContent::Child(child) => draw_child(context, element, container, look, child, state),
        ButtonContent::Slot { slot, labelled } => {
            if slot.hive.is_some() {
                return draw_hive_button(context, element, container, look, slot, labelled, state);
            }
            // An app showing its window rows holds the active one's row.
            let held = WidgetState {
                open: slot.active && !slot.attention && slot.children.is_empty(),
                ..pressed_only(state)
            };
            draw_plates(context, element, container, held, look)?;
            if slot.attention {
                draw_attention(context, &shape, plate, look)?;
            } else if slot.active && look.spec.is_console() {
                draw_open_ticks(context, plate, palette)?;
            }
            draw_slot(context, slot, plate, labelled, look)
        }
    }
}

/// Only the press: hover is the compositor's veil.
pub(super) fn pressed_only(state: WidgetState) -> WidgetState {
    WidgetState {
        hovered: false,
        pressed: state.pressed,
        open: false,
    }
}

/// The held attention plate, the console's ticks, and the pip.
fn draw_attention(
    context: &mut RenderContext<'_>,
    shape: &Shape,
    plate: LogicalRect,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    context.fill_shape(shape, Fill::Solid(palette.accent_open))?;
    if look.spec.is_console() {
        draw_open_ticks(context, plate, palette)?;
    }
    let pip = Shape::Hexagon {
        bounds: pip_rect(plate, look.spec.edge),
        point_depth: 2.5,
        axis: ShapeAxis::Horizontal,
    };
    context.fill_shape(&pip, Fill::Solid(palette.accent))
}

/// The icon, the title when labelled, and the running marks.
fn draw_slot(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    plate: LogicalRect,
    labelled: bool,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let edge = look.spec.edge;
    let cross = if edge.is_horizontal() {
        plate.height()
    } else {
        plate.width()
    };
    let side = if cross >= 32.0 {
        24.0
    } else if cross >= 28.0 {
        20.0
    } else {
        16.0
    };
    let opacity = if slot.hung { 0.5 } else { 1.0 };
    let icon = if labelled {
        let square = LogicalRect {
            right: plate.left + plate.height(),
            ..plate
        };
        let centred = icon_rect(square, edge, side);
        let left = plate.left + 8.0;
        LogicalRect {
            left,
            right: left + side,
            ..centred
        }
    } else {
        icon_rect(plate, edge, side)
    };
    draw_icon_box(context, slot, icon, opacity, palette)?;
    if labelled {
        draw_title(context, slot, plate, icon.right + 8.0, palette)?;
    }
    if let Some(tint) = slot
        .hive_tab
        .as_deref()
        .and_then(object_colour)
        .map(object_tint)
    {
        context.fill_rect(tab_rect(plate, edge), tint)?;
    }
    let tree_row = look.spec.is_wide();
    if !slot.active && !tree_row && (slot.windows > 0 || slot.starting) {
        let color = if slot.starting {
            palette.stroke_strong
        } else if slot.hung {
            palette.text_disabled
        } else {
            palette.text_tertiary
        };
        let hex_bars = look.spec.is_console() || look.spec.details.contains(Detail::HexBars);
        let scale = context.dpi_scale();
        for mark in indicator_rects(plate, edge, slot.windows, scale) {
            let length = mark.width().max(mark.height());
            let shape = if hex_bars {
                Shape::Hexagon {
                    bounds: mark,
                    point_depth: (length / 4.0).min(1.5),
                    axis: if edge.is_horizontal() {
                        ShapeAxis::Horizontal
                    } else {
                        ShapeAxis::Vertical
                    },
                }
            } else {
                Shape::RoundedRect {
                    bounds: mark,
                    radius: 1.5,
                }
            };
            context.fill_shape(&shape, Fill::Solid(color))?;
        }
    }
    Ok(())
}

/// The icon one pixel to one pixel, or the app's initial on a plate until the
/// device holds it.
fn draw_icon_box(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    bounds: LogicalRect,
    opacity: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    if let Some(of) = &slot.icon {
        let pixels = context
            .dpi_scale()
            .logical_to_physical(bounds.width())
            .max(1) as u32;
        if context.draw_image(icon_key(of, pixels), bounds, opacity)? {
            return Ok(());
        }
    }
    let dim = |color: Color| color.with_alpha(color.alpha * opacity);
    let plate = Shape::RoundedRect {
        bounds,
        radius: (bounds.width() * 0.22).round(),
    };
    context.fill_shape(&plate, Fill::Solid(dim(palette.surface_control)))?;
    context.draw_text(
        &slot.initial.to_string(),
        TextStyle::CaptionStrong,
        bounds,
        dim(palette.text_secondary),
        TextAlignment::Center,
    )
}

/// The title from `left` to the plate's end, with "Not responding" after it
/// for a hung window; the title trims before the suffix.
fn draw_title(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    plate: LogicalRect,
    left: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    let right = plate.right - 8.0;
    let mut title_right = right;
    if slot.hung {
        let suffix = "Not responding";
        let width = context.measure_text(suffix, TextStyle::Caption).width;
        let suffix_left = (right - width).max(left);
        title_right = suffix_left - 6.0;
        let suffix_rect = LogicalRect {
            left: suffix_left,
            right,
            ..plate
        };
        context.draw_text(
            suffix,
            TextStyle::Caption,
            suffix_rect,
            palette.text_tertiary,
            TextAlignment::Leading,
        )?;
    }
    if title_right <= left {
        return Ok(());
    }
    let rect = LogicalRect {
        left,
        right: title_right,
        ..plate
    };
    context.draw_text(
        &slot.label,
        TextStyle::Caption,
        rect,
        palette.text_primary,
        TextAlignment::Leading,
    )
}
