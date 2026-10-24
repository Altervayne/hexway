//! What every control in Start shares: its plate (pressed, held open, or at
//! rest), the keyboard focus around it, the glyph finish, and console capitals.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::copy::console_upper;
use crate::ui::start::{Start, Target};

/// A control plate's corner radius on premium.
const CONTROL_RADIUS: f32 = 6.0;

impl Start {
    /// The text a label shows in this style: console labels are capitals.
    pub(super) fn styled(&self, text: &str) -> String {
        match self.style {
            BarStyle::Premium => text.to_owned(),
            BarStyle::Console => console_upper(text),
        }
    }

    /// A control's plate shape: rounded on premium, chamfered on console.
    pub(super) fn control_shape(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: CONTROL_RADIUS },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
        }
    }

    /// A control's plate: pressed, held open, or at rest (`rest` may be none).
    pub(super) fn control_plate(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        target: Target,
        bounds: LogicalRect,
        rest: Option<Color>,
        held: bool,
    ) -> Result<(), RenderError> {
        let radius = CONTROL_RADIUS;
        let shape = self.control_shape(bounds);
        let fill = if self.pressed == Some(target) {
            Some(palette.plate_pressed)
        } else if held {
            Some(palette.plate_hover)
        } else {
            rest
        };
        if let Some(fill) = fill {
            context.fill_shape(&shape, Fill::Solid(fill))?;
        }
        if self.style == BarStyle::Console && rest.is_some() {
            context.outline_shape(&shape, palette.stroke_subtle)?;
        }
        if self.focus == Some(target) {
            self.draw_focus(context, palette, bounds, radius)?;
        }
        Ok(())
    }

    /// The keyboard focus around `bounds`.
    pub(super) fn draw_focus(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        radius: f32,
    ) -> Result<(), RenderError> {
        draw_focus_ring(context, palette, self.style, bounds, radius)
    }

    pub(in crate::ui::start) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }
}
