//! Drawing one window button: the held plate of the active window or the
//! plate of the call it makes (attention, an error or a pause), the pressed
//! plate, the app's icon one pixel to one pixel (its initial on a plate until
//! the icon arrives), the title on a labelled button or a Wide bar's row, the
//! running marks in the lane or the app's progress in their place, the app's
//! overlay icon, and the attention pip in front of them all, in the order
//! `paint_order` gives. The overflow tile is a rest plate with "+N" and the
//! plate of the first call inside it; a Wide bar's rows under an app are
//! drawn in `tree`, and an app's row holds its call only while they are
//! folded. The active line and the breaths are compositor layers, drawn
//! elsewhere.

// -- Crate Imports --
use super::call_plates::{CallKind, CallShown, call_plate_in, draw_call_plate, glow_toward, worst_call};
use super::icon_box::draw_icon_box;
use super::marks::{indicator_rects, pip_rect, slot_icon_rect};
use super::paint_order::{ButtonLayer, button_layers};
use super::slot_badges::{draw_overflow_disc, draw_slot_lane, draw_slot_overlay};
use super::tree::draw_child;
use super::{WindowChild, WindowSlot};
use crate::config::Detail;
use crate::render::theme::{object_colour, object_tint};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};
use crate::ui::bar::dock::draw_dock_button;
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
        /// An app inside it has an overlay icon.
        overlay: bool,
        /// The first call in order among the apps inside it.
        call: Option<CallKind>,
    },
    /// A row under an app's row on a Wide bar.
    Child(&'content WindowChild),
}

impl ButtonContent<'static> {
    /// The overflow tile holding `hidden`: how many, whether one wants
    /// attention or shows an overlay icon, and the first call among them.
    pub(in crate::ui::bar) fn overflow<'slot>(hidden: impl Iterator<Item = &'slot WindowSlot>) -> ButtonContent<'static> {
        let (count, attention, overlay, call) = hidden.fold((0, false, false, None), |(count, attention, overlay, call), slot| {
            let call = worst_call([call, slot.badge.call].into_iter());
            (count + 1, attention || slot.attention, overlay || slot.badge.overlay.is_some(), call)
        });
        ButtonContent::Overflow { count, attention, overlay, call: call.map(|call| call.kind) }
    }
}

/// The call whose plate `slot`'s button holds: its own, but on a Wide bar's
/// app row only while its window rows are folded, each row holding its own.
pub(in crate::ui::bar) fn slot_call(slot: &WindowSlot, wide: bool) -> Option<CallShown> {
    slot.badge.call.filter(|_| slot.hive.is_none() && (!wide || slot.children.is_empty()))
}

/// Whether `slot` draws its running marks: while its windows run or one
/// starts, but not on the active window, under a progress `lane` or on a
/// Wide bar's `tree_row`.
fn shows_running_marks(slot: &WindowSlot, lane: bool, tree_row: bool) -> bool {
    !lane && !slot.active && !tree_row && (slot.windows > 0 || slot.starting)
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
    if let ContainerKind::DockPlate(dock) = container {
        return draw_dock_button(context, element, dock.step, look, content, state);
    }
    let palette = look.palette;
    let plate = element.visual;
    let shape = plate_shape(element, container, look);
    match content {
        ButtonContent::Placeholder => Ok(()),
        ButtonContent::Overflow { count, attention, overlay, call } => {
            let held = look.beside_call(pressed_only(state), call.is_some());
            look.draw_rest_plate(context, &shape, held)?;
            if look.spec.is_console() {
                context.outline_shape(&shape, palette.stroke_subtle)?;
            }
            draw_plates(context, element, container, held, look)?;
            for layer in button_layers(call.is_some(), attention, false, false, overlay && look.badges.overlays) {
                if layer == ButtonLayer::Overlay {
                    draw_overflow_disc(context, plate, look)?;
                    continue;
                }
                if layer != ButtonLayer::Face {
                    draw_layer(context, layer, (&shape, plate), call, look)?;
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
            let call = slot_call(slot, look.spec.is_wide()).map(|call| call.kind);
            // An app showing its window rows holds the active one's row.
            let held = WidgetState {
                open: slot.active && call.is_none() && slot.children.is_empty(),
                ..pressed_only(state)
            };
            draw_plates(context, element, container, look.beside_call(held, call.is_some()), look)?;
            let open_ticks = slot.active && look.spec.is_console();
            let overlay = look.badges.overlay_of(slot.badge).is_some();
            for layer in button_layers(call.is_some(), slot.attention, slot.watched, open_ticks, overlay) {
                match layer {
                    ButtonLayer::Face => draw_slot(context, slot, plate, labelled, look)?,
                    ButtonLayer::Overlay => draw_slot_overlay(context, slot, plate, labelled, look)?,
                    other => draw_layer(context, other, (&shape, plate), call, look)?,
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

/// One of a button's layers but its face, the plate `shape` in `plate`
/// holding `call`. Focus keeps every call's plate off and the pip alone;
/// attention's plate on console keeps its ticks. The watch's mark is hollow
/// in the pip's own corner, and the filled pip takes its place when the
/// watch fires.
fn draw_layer(
    context: &mut RenderContext<'_>,
    layer: ButtonLayer,
    (shape, plate): (&Shape, LogicalRect),
    call: Option<CallKind>,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let corner = Shape::Hexagon {
        bounds: pip_rect(plate, look.spec.edge),
        point_depth: 2.5,
        axis: ShapeAxis::Horizontal,
    };
    match (layer, call.filter(|_| look.attention.plate())) {
        (ButtonLayer::CallPlate, Some(kind)) => {
            let toward = glow_toward(look.spec.edge, look.spec.is_wide());
            draw_call_plate(context, shape, call_plate_in(kind, look, toward))?;
            if kind == CallKind::Attention && look.spec.is_console() {
                draw_open_ticks(context, plate, palette)?;
            }
            Ok(())
        }
        (ButtonLayer::OpenTicks, _) => draw_open_ticks(context, plate, palette),
        (ButtonLayer::Pip, _) => context.fill_shape(&corner, Fill::Solid(palette.accent)),
        (ButtonLayer::WatchMark, _) => context.outline_shape(&corner, palette.text_secondary),
        (ButtonLayer::CallPlate | ButtonLayer::Face | ButtonLayer::Overlay, _) => Ok(()),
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
    let lane = draw_slot_lane(context, slot, plate, labelled, look)?;
    if shows_running_marks(slot, lane, tree_row) {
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ButtonContent, shows_running_marks, slot_call};
    use crate::ui::bar::window_list::{CallKind, CallShown, OverlayShown, SlotBadge, WindowChild, WindowSlot};
    use crate::ui::bar::window_list_pointer_tests::slot;

    fn summary(slots: &[WindowSlot]) -> Option<(usize, bool, bool)> {
        match ButtonContent::overflow(slots.iter()) {
            ButtonContent::Overflow { count, attention, overlay, .. } => Some((count, attention, overlay)),
            _ => None,
        }
    }

    fn overflow_call(slots: &[WindowSlot]) -> Option<CallKind> {
        match ButtonContent::overflow(slots.iter()) {
            ButtonContent::Overflow { call, .. } => call,
            _ => None,
        }
    }

    fn calling(key: u64, kind: CallKind) -> WindowSlot {
        WindowSlot { badge: SlotBadge { call: Some(CallShown { kind, breath: None }), ..SlotBadge::default() }, ..slot(key, "a") }
    }

    #[test]
    fn the_overflow_tile_counts_its_apps_and_marks_any_attention_or_overlay_inside() {
        let plain = || slot(1, "a");
        let calling = WindowSlot { attention: true, ..slot(2, "b") };
        let dotted = WindowSlot {
            badge: SlotBadge { overlay: Some(OverlayShown { epoch: 1, sequence: 3, previous: None }), ..SlotBadge::default() },
            ..slot(3, "c")
        };
        assert_eq!(summary(&[]), Some((0, false, false)));
        assert_eq!(summary(&[plain(), plain()]), Some((2, false, false)));
        assert_eq!(summary(&[calling.clone(), plain()]), Some((2, true, false)));
        assert_eq!(summary(&[plain(), dotted.clone()]), Some((2, false, true)), "one overlay is enough");
        assert_eq!(summary(&[dotted, plain(), calling]), Some((3, true, true)));
    }

    #[test]
    fn the_overflow_tile_holds_the_first_call_in_order_inside_it() {
        assert_eq!(overflow_call(&[slot(1, "a")]), None);
        assert_eq!(overflow_call(&[calling(1, CallKind::Paused), slot(2, "b")]), Some(CallKind::Paused));
        let all = [calling(1, CallKind::Paused), calling(2, CallKind::Error), calling(3, CallKind::Attention)];
        assert_eq!(overflow_call(&all), Some(CallKind::Error));
        assert_eq!(overflow_call(&[calling(1, CallKind::Paused), calling(3, CallKind::Attention)]), Some(CallKind::Attention));
    }

    #[test]
    fn an_app_row_on_a_wide_bar_holds_its_call_only_while_its_rows_are_folded() {
        let failing = calling(1, CallKind::Error);
        assert_eq!(slot_call(&failing, false).map(|call| call.kind), Some(CallKind::Error));
        assert_eq!(slot_call(&failing, true).map(|call| call.kind), Some(CallKind::Error), "folded");
        let row = WindowChild { key: 7, window: Some(7), title: String::new(), active: false, member: None, badge: failing.badge, hung: false };
        let open = WindowSlot { children: vec![row], ..failing.clone() };
        assert_eq!(slot_call(&open, true), None, "the failing window's own row holds it");
        assert!(slot_call(&open, false).is_some(), "a docked button has no rows");
        assert_eq!(slot_call(&slot(2, "b"), false), None);
    }

    #[test]
    fn the_running_marks_stand_down_under_a_lane_on_the_active_window_and_on_a_tree_row() {
        let running = slot(1, "a");
        assert!(shows_running_marks(&running, false, false));
        assert!(!shows_running_marks(&running, true, false), "the lane takes their place");
        assert!(!shows_running_marks(&running, false, true), "a Wide bar's row");
        assert!(!shows_running_marks(&WindowSlot { active: true, ..running.clone() }, false, false), "the active line");
        let pinned = WindowSlot { windows: 0, ..running.clone() };
        assert!(!shows_running_marks(&pinned, false, false), "nothing runs");
        assert!(shows_running_marks(&WindowSlot { starting: true, ..pinned.clone() }, false, false), "starting");
        assert!(!shows_running_marks(&WindowSlot { starting: true, ..pinned }, true, false));
    }
}
