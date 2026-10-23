//! Drawing a hive on the bar: the one element with a plate at rest, held
//! while the hive is the active one, its monogram hexagon in the hive's
//! colour, a tab of its tint on the plate's far edge, a segment per member in
//! the indicator lane (lit while open), the "3/4" count while some members are
//! closed, and a ring while its windows stand elsewhere than it saved. On a
//! Wide bar it is a row: the mark, the name and how many are open. The active
//! line is the window list's own layer.

// -- Crate Imports --
use super::HiveSegment;
use super::hive_parts::{MarkColours, draw_count, draw_hive_row, draw_monogram_hexagon, tab_rect};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::{draw_open_ticks, draw_plates, plate_shape};
use crate::ui::bar::spec::BarLook;
use crate::ui::bar::window_list::{WindowSlot, icon_rect, pip_rect, segment_rects};
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::start::icon_key;
use crate::ui::widget::WidgetState;

/// Draw a hive's button in `element`'s rect.
pub(in crate::ui::bar) fn draw_hive_button(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    container: ContainerKind,
    look: &BarLook<'_>,
    slot: &WindowSlot,
    labelled: bool,
    state: WidgetState,
) -> Result<(), RenderError> {
    let Some(face) = &slot.hive else {
        return Ok(());
    };
    let palette = look.palette;
    let plate = element.visual;
    let shape = plate_shape(element, container, look);
    context.fill_shape(&shape, Fill::Solid(palette.plate_rest))?;
    if look.spec.is_console() {
        context.outline_shape(&shape, palette.stroke_subtle)?;
    }
    let held = WidgetState {
        hovered: false,
        pressed: state.pressed,
        open: slot.active,
    };
    draw_plates(context, element, container, held, look)?;
    if slot.active && look.spec.is_console() {
        draw_open_ticks(context, plate, palette)?;
    }
    let colours = MarkColours::of(face, palette);
    if look.spec.is_wide() {
        return draw_hive_row(context, plate, slot, face, &colours, look);
    }
    let edge = look.spec.edge;
    let cross = if edge.is_horizontal() {
        plate.height()
    } else {
        plate.width()
    };
    let (width, height) = if cross >= 32.0 {
        (26.0, 21.0)
    } else if cross >= 28.0 {
        (22.0, 18.0)
    } else {
        (18.0, 14.0)
    };
    let square = icon_rect(plate, edge, width);
    let step = if face.count.is_some() { 4.0 } else { 0.0 };
    let (across, down) = if edge.is_horizontal() {
        (-step, 0.0)
    } else {
        (0.0, -step)
    };
    let center = if labelled {
        (
            plate.left + 8.0 + width / 2.0,
            (square.top + square.bottom) / 2.0,
        )
    } else {
        (
            (square.left + square.right) / 2.0 + across,
            (square.top + square.bottom) / 2.0 + down,
        )
    };
    if labelled {
        let end = if face.count.is_some() { 30.0 } else { 10.0 };
        context.draw_text(
            &slot.label,
            TextStyle::Body,
            LogicalRect {
                left: plate.left + 8.0 + width + 8.0,
                right: plate.right - end,
                ..plate
            },
            palette.text_primary,
            TextAlignment::Leading,
        )?;
    }
    let monogram: String = if cross < 28.0 {
        face.monogram.chars().take(1).collect()
    } else {
        face.monogram.clone()
    };
    let glyph = face.glyph.as_deref().and_then(glyph_for_token);
    // The window buttons' icon side, which the bar asks the picture for.
    let side = if cross >= 32.0 {
        24.0
    } else if cross >= 28.0 {
        20.0
    } else {
        16.0
    };
    let pictured = draw_hive_picture(context, slot, center, side)?;
    if !pictured {
        draw_monogram_hexagon(context, center, (width, height), (&monogram, glyph), &colours)?;
    }
    // On a bar with room past the plate, the tab and the count are drawn
    // outside it, after every element (see `outer_marks`).
    let outside = super::outer_marks::marks_outside(look.spec);
    if !outside {
        context.fill_rect(tab_rect(plate, edge), colours.tint)?;
    }
    if !slot.active {
        let scale = context.dpi_scale();
        let marks = segment_rects(plate, edge, face.segments.len().min(5), scale);
        for (rect, segment) in marks.into_iter().zip(&face.segments) {
            let bar = Shape::RoundedRect {
                bounds: rect,
                radius: 1.0,
            };
            match segment {
                HiveSegment::Open => {
                    context.fill_shape(&bar, Fill::Solid(palette.text_tertiary))?
                }
                HiveSegment::Closed => {
                    context.fill_shape(&bar, Fill::Solid(palette.stroke_strong))?
                }
                HiveSegment::Unreachable => context.outline_shape(&bar, palette.text_tertiary)?,
            }
        }
    }
    if let Some((open, all)) = face.count {
        if !outside {
            draw_count(context, plate, edge, &format!("{open}/{all}"), palette)?;
        }
    } else if face.changed {
        let ring = pip_rect(plate, edge);
        let middle = (
            (ring.left + ring.right) / 2.0,
            (ring.top + ring.bottom) / 2.0,
        );
        let bounds = LogicalRect {
            left: middle.0 - 3.0,
            top: middle.1 - 3.0,
            right: middle.0 + 3.0,
            bottom: middle.1 + 3.0,
        };
        let width = context.dpi_scale().glyph_stroke();
        context.stroke_shape(
            &Shape::RoundedRect {
                bounds,
                radius: 3.0,
            },
            width,
            palette.text_secondary,
        )?;
    }
    Ok(())
}

/// The hive's own picture, in a square of `side` centred on `center`, once
/// the device holds it; false, drawing nothing, until then or without one.
fn draw_hive_picture(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    center: (f32, f32),
    side: f32,
) -> Result<bool, RenderError> {
    let Some(of) = &slot.icon else {
        return Ok(false);
    };
    let bounds = LogicalRect {
        left: (center.0 - side / 2.0).round(),
        top: (center.1 - side / 2.0).round(),
        right: (center.0 - side / 2.0).round() + side,
        bottom: (center.1 - side / 2.0).round() + side,
    };
    let pixels = context.dpi_scale().logical_to_physical(side).max(1) as u32;
    context.draw_image(icon_key(of, pixels), bounds, 1.0)
}
