//! Drawing one window button: the held plate of the active window or of one
//! that wants attention, the pressed plate, the app's icon one pixel to one
//! pixel (its initial on a plate until the icon arrives), the title on a
//! labelled button or a Wide bar's row, the running marks in the lane, and the
//! attention pip in front of them all, in the order `paint_order` gives. The
//! overflow tile is a rest plate with "+N"; a Wide bar's
//! rows under an app are drawn in `tree`. The active line and the attention
//! pulse are compositor layers, drawn elsewhere.

// -- Crate Imports --
use super::icon_box::draw_icon_box;
use super::marks::{indicator_rects, pip_rect, slot_icon_rect};
use super::paint_order::{ButtonLayer, button_layers};
use super::tree::draw_child;
use super::{WindowChild, WindowSlot};
use crate::config::Detail;
use crate::render::theme::{object_colour, object_tint};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::bar::hives::{draw_hive_button, tab_rect};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::{draw_open_ticks, draw_plates, plate_shape};
use crate::ui::bar::spec::BarLook;
use crate::ui::copy::NOT_RESPONDING;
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
            for layer in button_layers(attention, false, false) {
                if layer != ButtonLayer::Face {
                    draw_layer(context, layer, &shape, plate, look)?;
                    continue;
                }
                let style = if plate.height().min(plate.width()) >= 32.0 {
                    TextStyle::BarValue
                } else {
                    TextStyle::CaptionStrong
                };
                let text = format!("+{}", count.min(99));
                context.draw_text(&text, style, plate, palette.text_secondary, TextAlignment::Center)?;
            }
            Ok(())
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
            let open_ticks = slot.active && look.spec.is_console();
            for layer in button_layers(slot.attention, slot.watched, open_ticks) {
                match layer {
                    ButtonLayer::Face => draw_slot(context, slot, plate, labelled, look)?,
                    other => draw_layer(context, other, &shape, plate, look)?,
                }
            }
            Ok(())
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

/// One of a button's layers but its face. Quiet mode and Focus keep the
/// attention plate off and the pip alone; the watch's mark is hollow in the
/// pip's own corner, and the filled pip takes its place when the watch fires.
fn draw_layer(
    context: &mut RenderContext<'_>,
    layer: ButtonLayer,
    shape: &Shape,
    plate: LogicalRect,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let corner = Shape::Hexagon {
        bounds: pip_rect(plate, look.spec.edge),
        point_depth: 2.5,
        axis: ShapeAxis::Horizontal,
    };
    match layer {
        ButtonLayer::AttentionPlate if look.attention.plate() => {
            context.fill_shape(shape, Fill::Solid(palette.accent_open))?;
            if look.spec.is_console() {
                draw_open_ticks(context, plate, palette)?;
            }
            Ok(())
        }
        ButtonLayer::OpenTicks => draw_open_ticks(context, plate, palette),
        ButtonLayer::Pip => context.fill_shape(&corner, Fill::Solid(palette.accent)),
        ButtonLayer::WatchMark => context.outline_shape(&corner, palette.text_secondary),
        ButtonLayer::AttentionPlate | ButtonLayer::Face => Ok(()),
    }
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
    let opacity = if slot.hung { 0.5 } else { 1.0 };
    let icon = slot_icon_rect(plate, edge, labelled);
    draw_icon_box(context, slot, icon, opacity, palette)?;
    if labelled {
        draw_title(context, slot, plate, icon.right + 8.0, look)?;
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

/// The title from `left` to the plate's end, with "Not responding" after it
/// for a hung window; the title trims before the suffix.
fn draw_title(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    plate: LogicalRect,
    left: f32,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let right = plate.right - 8.0;
    let mut title_right = right;
    if slot.hung {
        let suffix = look.catalog.text(NOT_RESPONDING);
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
