//! The Start button: the mark, alone when compact, or leading a search field
//! with a "Search" placeholder. A docked field sits in a framed box inside the
//! element; on islands the island itself is the field. While the hub it opened
//! is up the placeholder gives way, so only one search box is on screen. A
//! click opens the hub, which the application anchors to this button.

// -- Crate Imports --
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::bar::WidgetFrame;
use crate::ui::glyphs::{MarkLook, draw_mark, mark_width};
use crate::ui::widget::{Widget, WidgetAction};

/// The placeholder in the field.
const PLACEHOLDER: &str = "Search";
/// Where the mark starts in a field: inside a docked frame, and clear of an
/// island's hexagon point.
const DOCKED_FIELD_PADDING: f32 = 8.0;
const ISLAND_FIELD_PADDING: f32 = 14.0;
/// The gap after the mark, and the docked frame's inset across the field.
const FIELD_GAP: f32 = 8.0;
const FRAME_INSET: f32 = 4.0;
/// The placeholder's line box.
const PLACEHOLDER_HEIGHT: f32 = 20.0;

/// Where the mark's centre sits in a Start element.
pub(in crate::ui) fn mark_center(
    bounds: LogicalRect,
    compact: bool,
    islands: bool,
) -> LogicalPoint {
    let middle_y = bounds.top + bounds.height() / 2.0;
    if compact {
        return LogicalPoint {
            x: bounds.left + bounds.width() / 2.0,
            y: middle_y,
        };
    }
    let padding = if islands {
        ISLAND_FIELD_PADDING
    } else {
        DOCKED_FIELD_PADDING
    };
    LogicalPoint {
        x: bounds.left + padding + mark_width() / 2.0,
        y: middle_y,
    }
}

// ################
// # Start button #
// ################

pub(in crate::ui) struct StartButton;

impl Widget for StartButton {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let look = if frame.state.open {
            MarkLook::Open
        } else if spec.is_console() {
            MarkLook::Console
        } else {
            MarkLook::Rest
        };
        let center = mark_center(bounds, frame.compact, spec.is_islands());

        if !frame.compact && !spec.is_islands() {
            let field = LogicalRect {
                top: bounds.top + FRAME_INSET,
                bottom: bounds.bottom - FRAME_INSET,
                ..bounds
            };
            let shape = if spec.is_console() {
                Shape::Chamfer {
                    bounds: field,
                    cut: 4.0,
                }
            } else {
                Shape::RoundedRect {
                    bounds: field,
                    radius: 8.0,
                }
            };
            context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
            context.outline_shape(&shape, palette.stroke_subtle)?;
        }
        draw_mark(context, center, look, palette)?;

        if frame.compact || frame.state.open {
            return Ok(());
        }
        let text_left = center.x + mark_width() / 2.0 + FIELD_GAP;
        let placeholder = LogicalRect {
            left: text_left,
            top: center.y - PLACEHOLDER_HEIGHT / 2.0,
            right: bounds.right - DOCKED_FIELD_PADDING,
            bottom: center.y + PLACEHOLDER_HEIGHT / 2.0,
        };
        context.draw_text(
            PLACEHOLDER,
            TextStyle::Body,
            placeholder,
            palette.text_tertiary,
            TextAlignment::Leading,
        )
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenCommandHub
    }
}
