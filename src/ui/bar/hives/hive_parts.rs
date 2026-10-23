//! The parts of a hive's button besides its plate: the colours its mark
//! wears, the monogram hexagon, the tab of its tint on the plate's far edge,
//! the "3/4" pill, and its row on a Wide bar. Each sits in the bar's own
//! terms, so one rule serves every edge.

// -- Crate Imports --
use super::HiveFace;
use crate::config::DockEdge;
use crate::render::theme::{Palette, label_colour_on, object_colour, object_tint};
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, GlyphFinish, LogicalRect, RenderContext, Shape,
    ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::bar::spec::BarLook;
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::glyphs::glyph_tools::{CHEVRON_DOWN, CHEVRON_UP};
use crate::ui::bar::window_list::WindowSlot;
use crate::ui::copy::{HIVE_ACTIVE, HIVE_ALL_OPEN, HIVE_NONE_OPEN, HIVE_OPEN_OF};

/// The side of the cell that folds a hive's member rows out.
const EXPAND_SIDE: f32 = 24.0;

/// The tab's length along the far edge, and its thickness.
const TAB_LENGTH: f32 = 20.0;
const TAB_THICKNESS: f32 = 2.0;
/// The count pill's height and side padding.
const PILL_HEIGHT: f32 = 12.0;
const PILL_PADDING: f32 = 3.0;

/// The colours a hive's mark wears: its object colour and tint, or neutral
/// for a hive with none.
pub(super) struct MarkColours {
    pub(super) fill: Color,
    pub(super) tint: Color,
    pub(super) ink: Color,
}

impl MarkColours {
    pub(super) fn of(face: &HiveFace, palette: &Palette) -> MarkColours {
        match face.color.as_deref().and_then(object_colour) {
            Some(fill) => MarkColours {
                fill,
                tint: object_tint(fill),
                ink: label_colour_on(fill, palette).unwrap_or(palette.text_primary),
            },
            None => MarkColours {
                fill: palette.surface_control,
                tint: palette.stroke_strong,
                ink: palette.text_primary,
            },
        }
    }
}

/// The monogram hexagon, flat on top, `size` wide and tall around `center`.
pub(super) fn draw_monogram_hexagon(
    context: &mut RenderContext<'_>,
    center: (f32, f32),
    size: (f32, f32),
    (monogram, glyph): (&str, Option<&Glyph>),
    colours: &MarkColours,
) -> Result<(), RenderError> {
    let bounds = LogicalRect {
        left: (center.0 - size.0 / 2.0).round(),
        top: (center.1 - size.1 / 2.0).round(),
        right: (center.0 - size.0 / 2.0).round() + size.0,
        bottom: (center.1 - size.1 / 2.0).round() + size.1,
    };
    let hexagon = Shape::Hexagon {
        bounds,
        point_depth: (size.0 * 6.0 / 26.0).round(),
        axis: ShapeAxis::Horizontal,
    };
    context.fill_shape(&hexagon, Fill::Solid(colours.fill))?;
    context.outline_shape(&hexagon, colours.tint)?;
    if let Some(glyph) = glyph {
        let inset = (size.1 * 0.2).round();
        let glyph_box = LogicalRect {
            left: (center.0 - size.1 / 2.0 + inset).round(),
            top: bounds.top + inset,
            right: (center.0 + size.1 / 2.0 - inset).round(),
            bottom: bounds.bottom - inset,
        };
        return context.stroke_glyph(glyph, glyph_box, colours.ink, GlyphFinish::Round);
    }
    context.draw_text(
        monogram,
        TextStyle::Label,
        bounds,
        colours.ink,
        TextAlignment::Center,
    )
}

/// A hive's mark as its button draws it, `size` wide and tall around
/// `center`, for a view outside the bar: its letters or its own glyph, in its
/// colour.
pub(in crate::ui) fn draw_hive_mark(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    (center, size): ((f32, f32), (f32, f32)),
    face: &HiveFace,
) -> Result<(), RenderError> {
    let colours = MarkColours::of(face, palette);
    let glyph = face.glyph.as_deref().and_then(glyph_for_token);
    draw_monogram_hexagon(context, center, size, (&face.monogram, glyph), &colours)
}

/// The tab on the plate's far edge, inside it.
pub(in crate::ui::bar) fn tab_rect(plate: LogicalRect, edge: DockEdge) -> LogicalRect {
    let (center_x, center_y) = (
        (plate.left + plate.right) / 2.0,
        (plate.top + plate.bottom) / 2.0,
    );
    let along = |center: f32| (center - TAB_LENGTH / 2.0, center + TAB_LENGTH / 2.0);
    match edge {
        DockEdge::Bottom => {
            let (left, right) = along(center_x);
            LogicalRect {
                left,
                right,
                top: plate.top,
                bottom: plate.top + TAB_THICKNESS,
            }
        }
        DockEdge::Top => {
            let (left, right) = along(center_x);
            LogicalRect {
                left,
                right,
                top: plate.bottom - TAB_THICKNESS,
                bottom: plate.bottom,
            }
        }
        DockEdge::Left => {
            let (top, bottom) = along(center_y);
            LogicalRect {
                top,
                bottom,
                left: plate.right - TAB_THICKNESS,
                right: plate.right,
            }
        }
        DockEdge::Right => {
            let (top, bottom) = along(center_y);
            LogicalRect {
                top,
                bottom,
                left: plate.left,
                right: plate.left + TAB_THICKNESS,
            }
        }
    }
}

/// The "3/4" pill in the far-side corner at the end of the bar, inset 1.
pub(in crate::ui::bar) fn draw_count(
    context: &mut RenderContext<'_>,
    plate: LogicalRect,
    edge: DockEdge,
    text: &str,
    palette: &Palette,
) -> Result<(), RenderError> {
    let width = (context.measure_text(text, TextStyle::Readout).width + PILL_PADDING * 2.0).ceil();
    let (left, top) = match edge {
        DockEdge::Bottom => (plate.right - 1.0 - width, plate.top + 1.0),
        DockEdge::Top => (plate.right - 1.0 - width, plate.bottom - 1.0 - PILL_HEIGHT),
        DockEdge::Left => (plate.right - 1.0 - width, plate.bottom - 1.0 - PILL_HEIGHT),
        DockEdge::Right => (plate.left + 1.0, plate.bottom - 1.0 - PILL_HEIGHT),
    };
    let bounds = LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + PILL_HEIGHT,
    };
    let pill = Shape::RoundedRect {
        bounds,
        radius: PILL_HEIGHT / 2.0,
    };
    context.fill_shape(&pill, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&pill, palette.surface_base)?;
    context.draw_text(
        text,
        TextStyle::Readout,
        bounds,
        palette.text_secondary,
        TextAlignment::Center,
    )
}

/// The cell at a Wide bar's hive row's far end that folds its member rows
/// out and back.
pub(in crate::ui::bar) fn expand_cell(row: LogicalRect) -> LogicalRect {
    let left = row.right - 3.0 - 4.0 - EXPAND_SIDE;
    LogicalRect {
        left,
        top: row.top + 6.0,
        right: left + EXPAND_SIDE,
        bottom: row.top + 6.0 + EXPAND_SIDE,
    }
}

/// A Wide bar's hive row: a rail of its tint on the far edge, the mark at
/// 12, the name, how many of its windows are open, and the cell that folds
/// its members out.
pub(super) fn draw_hive_row(
    context: &mut RenderContext<'_>,
    row: LogicalRect,
    slot: &WindowSlot,
    face: &HiveFace,
    colours: &MarkColours,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let catalog = look.catalog;
    let middle = (row.top + row.bottom) / 2.0;
    draw_monogram_hexagon(
        context,
        (row.left + 12.0 + 12.0, middle),
        (24.0, 20.0),
        (&face.monogram, face.glyph.as_deref().and_then(glyph_for_token)),
        colours,
    )?;
    context.fill_rect(
        LogicalRect {
            left: row.right - 3.0,
            ..row
        },
        colours.tint,
    )?;
    let status = match face.count {
        _ if slot.active => catalog.text(HIVE_ACTIVE).to_owned(),
        Some((open, all)) => catalog.count(HIVE_OPEN_OF, open, [&all.to_string()]),
        None if slot.windows > 0 => catalog.text(HIVE_ALL_OPEN).to_owned(),
        None => catalog.text(HIVE_NONE_OPEN).to_owned(),
    };
    let status_width = context
        .measure_text(&status, TextStyle::Caption)
        .width
        .ceil();
    let cell = expand_cell(row);
    let expandable = !face.segments.is_empty();
    let status_end = if expandable { cell.left - 8.0 } else { row.right - 8.0 };
    if expandable {
        let chevron = if slot.children.is_empty() { &CHEVRON_DOWN } else { &CHEVRON_UP };
        let glyph = LogicalRect {
            left: cell.left + 6.0,
            top: cell.top + 6.0,
            right: cell.right - 6.0,
            bottom: cell.bottom - 6.0,
        };
        let finish = if look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(chevron, glyph, palette.text_secondary, finish)?;
    }
    let status_rect = LogicalRect {
        left: status_end - status_width,
        right: status_end,
        ..row
    };
    context.draw_text(
        &status,
        TextStyle::Caption,
        status_rect,
        palette.text_tertiary,
        TextAlignment::Leading,
    )?;
    context.draw_text(
        &slot.label,
        TextStyle::BodyStrong,
        LogicalRect {
            left: row.left + 44.0,
            right: status_rect.left - 8.0,
            ..row
        },
        palette.text_primary,
        TextAlignment::Leading,
    )
}
