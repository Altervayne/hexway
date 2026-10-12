//! The chip's buttons: a close glyph (Stop while running, close on a line
//! other than the Bluetooth guard's countdown) and the text buttons (Retry,
//! Skip, Stop, Undo, Keep off), each kept with where it was drawn so a click
//! lands on what shows, and the boxes they sit in.

// -- Crate Imports --
use super::RunChipAction;
use super::chip::{CLOSE_SIDE, RunChip};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_edit;

impl RunChip {
    /// The close-glyph button ending at `right`: Stop, or `action`. Returns
    /// its left edge.
    pub(super) fn button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        right: f32,
        center: f32,
        action: Option<RunChipAction>,
    ) -> Result<f32, RenderError> {
        let action = action.unwrap_or(RunChipAction::Stop);
        let bounds = LogicalRect {
            left: right - CLOSE_SIDE,
            top: center - CLOSE_SIDE / 2.0,
            right,
            bottom: center + CLOSE_SIDE / 2.0,
        };
        if self.hover == Some(action) || self.pressed == Some(action) {
            let fill = if self.pressed == Some(action) {
                palette.surface_pressed
            } else {
                palette.surface_control
            };
            context.fill_shape(
                &Shape::RoundedRect {
                    bounds,
                    radius: 6.0,
                },
                Fill::Solid(fill),
            )?;
        }
        let glyph = inset(bounds, 7.0);
        context.stroke_glyph(
            &glyph_edit::CLOSE,
            glyph,
            palette.text_secondary,
            self.finish(),
        )?;
        self.hits.push((bounds, action));
        Ok(bounds.left)
    }

    pub(super) fn text_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        action: RunChipAction,
    ) -> Result<(), RenderError> {
        let fill = if self.pressed == Some(action) {
            palette.surface_pressed
        } else if self.hover == Some(action) {
            palette.plate_hover
        } else {
            palette.surface_control
        };
        context.fill_shape(
            &Shape::RoundedRect {
                bounds,
                radius: 6.0,
            },
            Fill::Solid(fill),
        )?;
        context.draw_text(
            label,
            TextStyle::Caption,
            bounds,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, action));
        Ok(())
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            Some(BarStyle::Console) => GlyphFinish::Square,
            _ => GlyphFinish::Round,
        }
    }
}

/// A one-line text box from `left` to `right`, centred on `center`.
pub(super) fn row(left: f32, right: f32, center: f32) -> LogicalRect {
    LogicalRect {
        left,
        top: center - 10.0,
        right: right.max(left),
        bottom: center + 10.0,
    }
}

pub(super) fn inset(bounds: LogicalRect, amount: f32) -> LogicalRect {
    LogicalRect {
        left: bounds.left + amount,
        top: bounds.top + amount,
        right: bounds.right - amount,
        bottom: bounds.bottom - amount,
    }
}
