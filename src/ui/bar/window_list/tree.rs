//! A Wide bar's rows under an app's row: a window's title on a guide down the
//! icon's column, the active window's row held, its window's overlay icon at
//! 12 before the row's end (half seen while the window stopped responding),
//! and "New window" as a plus and the words. A hive's member rows are drawn
//! in `member_row`.

// -- Crate Imports --
use super::WindowChild;
use super::badge_draw::{child_overlay, draw_overlay};
use super::badges::row_end_overlay;
use super::button::pressed_only;
use crate::render::{
    Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::draw_plates;
use crate::ui::bar::spec::BarLook;
use crate::ui::copy::NEW_WINDOW;
use crate::ui::glyphs::glyph_edit::PLUS;
use crate::ui::widget::WidgetState;

/// A window row, or the "New window" row, under an app's row: a guide down
/// the icon's column, then the title, or a plus and "New window".
pub(super) fn draw_child(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    container: ContainerKind,
    look: &BarLook<'_>,
    child: &WindowChild,
    state: WidgetState,
) -> Result<(), RenderError> {
    if let Some(member) = &child.member {
        return super::member_row::draw_member_row(context, (element, container), look, (child, member), state);
    }
    let palette = look.palette;
    let row = element.visual;
    let held = WidgetState {
        open: child.active,
        ..pressed_only(state)
    };
    draw_plates(context, element, container, held, look)?;
    let pixel = context.dpi_scale().device_pixel();
    let guide = LogicalRect {
        left: row.left + 19.0,
        right: row.left + 19.0 + pixel,
        ..row
    };
    context.fill_rect(guide, palette.stroke_subtle)?;
    let mut text = LogicalRect {
        left: row.left + 40.0,
        right: row.right - 12.0,
        ..row
    };
    if let Some((overlay, opacity)) = child_overlay(child, look.badges) {
        let corner = row_end_overlay(row, context.dpi_scale());
        draw_overlay(context, overlay, corner, opacity)?;
        text.right = corner.left - 8.0;
    }
    if child.window.is_some() {
        return context.draw_text(
            &child.title,
            TextStyle::Caption,
            text,
            palette.text_primary,
            TextAlignment::Leading,
        );
    }
    let middle = (row.top + row.bottom) / 2.0;
    let glyph = LogicalRect {
        left: text.left,
        top: middle - 6.0,
        right: text.left + 12.0,
        bottom: middle + 6.0,
    };
    let finish = if look.spec.is_console() {
        GlyphFinish::Square
    } else {
        GlyphFinish::Round
    };
    context.stroke_glyph(&PLUS, glyph, palette.text_secondary, finish)?;
    context.draw_text(
        look.catalog.text(NEW_WINDOW),
        TextStyle::Caption,
        LogicalRect {
            left: glyph.right + 6.0,
            ..text
        },
        palette.text_secondary,
        TextAlignment::Leading,
    )
}
