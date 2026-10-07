//! What every control in Start shares: its plate (pressed, held open, or at
//! rest), the keyboard focus around it, the glyph finish, and console capitals.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape,
};
use crate::ui::start::{Start, Target};

impl Start {
    /// The text a label shows in this style: console labels are capitals.
    pub(super) fn styled(&self, text: &str) -> String {
        match self.style {
            BarStyle::Premium => text.to_owned(),
            BarStyle::Console => text.to_uppercase(),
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
        let (radius, cut) = (6.0, 4.0);
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer { bounds, cut },
        };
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

    /// The keyboard focus around `bounds`: a 2 DIP accent ring 2 outside it, or
    /// the console's corner brackets.
    pub(super) fn draw_focus(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        radius: f32,
    ) -> Result<(), RenderError> {
        let ring = LogicalRect {
            left: bounds.left - 3.0,
            top: bounds.top - 3.0,
            right: bounds.right + 3.0,
            bottom: bounds.bottom + 3.0,
        };
        match self.style {
            BarStyle::Premium => context.stroke_shape(
                &Shape::RoundedRect {
                    bounds: ring,
                    radius: radius + 3.0,
                },
                2.0,
                palette.accent,
            ),
            BarStyle::Console => {
                let arm = 10.0;
                let corners = [
                    (ring.left, ring.top, 1.0, 1.0),
                    (ring.right, ring.top, -1.0, 1.0),
                    (ring.left, ring.bottom, 1.0, -1.0),
                    (ring.right, ring.bottom, -1.0, -1.0),
                ];
                for (x, y, across, down) in corners {
                    let horizontal = LogicalRect {
                        left: x.min(x + across * arm),
                        top: y.min(y + down * 2.0),
                        right: x.max(x + across * arm),
                        bottom: y.max(y + down * 2.0),
                    };
                    let vertical = LogicalRect {
                        left: x.min(x + across * 2.0),
                        top: y.min(y + down * arm),
                        right: x.max(x + across * 2.0),
                        bottom: y.max(y + down * arm),
                    };
                    context.fill_rect(horizontal, palette.accent)?;
                    context.fill_rect(vertical, palette.accent)?;
                }
                Ok(())
            }
        }
    }

    pub(in crate::ui::start) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }
}
