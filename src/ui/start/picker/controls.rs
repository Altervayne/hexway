//! The picker's controls: a cell of a grid, a segment of a segmented
//! control, a plate button and a text action, each recording its place for
//! the pointer as it is drawn.

// -- Crate Imports --
use super::PickerHit;
use super::draw::rect;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::start::Start;
use crate::ui::start::target::Target;

impl Start {
    pub(super) fn control_fill(&self, hit: PickerHit, on: bool, palette: &Palette) -> Color {
        let target = Some(Target::Picker(hit));
        if self.pressed == target || on {
            palette.surface_pressed
        } else if self.hover == target {
            palette.plate_hover
        } else {
            palette.surface_control
        }
    }

    pub(super) fn cell(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        on: bool,
        hit: PickerHit,
    ) -> Result<(), RenderError> {
        let shape = Shape::RoundedRect {
            bounds,
            radius: 6.0,
        };
        context.fill_shape(&shape, Fill::Solid(self.control_fill(hit, false, palette)))?;
        if on {
            context.outline_shape(&shape, palette.accent)?;
        }
        self.hits.push((bounds, Target::Picker(hit)));
        Ok(())
    }

    pub(super) fn segment(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        on: bool,
        hit: PickerHit,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, self.control_fill(hit, on, palette))?;
        context.outline_shape(&Shape::Rect(bounds), palette.stroke_subtle)?;
        let ink = if on {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        context.draw_text(
            label,
            TextStyle::Caption,
            bounds,
            ink,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, Target::Picker(hit)));
        Ok(())
    }

    pub(super) fn button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        hit: PickerHit,
    ) -> Result<(), RenderError> {
        let shape = Shape::RoundedRect {
            bounds,
            radius: 6.0,
        };
        context.fill_shape(&shape, Fill::Solid(self.control_fill(hit, false, palette)))?;
        context.draw_text(
            label,
            TextStyle::Caption,
            bounds,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, Target::Picker(hit)));
        Ok(())
    }

    /// A text action whose top-right corner is `corner`. Returns its left
    /// edge.
    pub(super) fn text_action(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        label: &str,
        corner: LogicalPoint,
        hit: PickerHit,
        accent: bool,
    ) -> Result<f32, RenderError> {
        let width = context.measure_text(label, TextStyle::Caption).width.ceil() + 8.0;
        let bounds = rect(corner.x - width, corner.y, width, 20.0);
        let hovered = self.hover == Some(Target::Picker(hit));
        let ink = match (accent, hovered) {
            (true, _) => palette.accent,
            (false, true) => palette.text_primary,
            (false, false) => palette.text_secondary,
        };
        context.draw_text(
            label,
            TextStyle::Caption,
            bounds,
            ink,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, Target::Picker(hit)));
        Ok(bounds.left)
    }
}
