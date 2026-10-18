//! Glyphs: small drawings (a magnifier, a lock, a gear) described as path
//! data on a square canvas, scaled to their box and stroked at the frame's
//! glyph weight, or filled where the drawing is solid (transport buttons, a
//! dot). Premium glyphs take round caps and joins, console ones square. A
//! glyph that carries its own colours, such as the logo, is filled in them by
//! every call, stroked or filled, the ink giving only its opacity. The data is
//! pure; `ui` owns the set.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_FIGURE_BEGIN, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, ID2D1PathGeometry1,
};
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::LogicalRect;
use super::render_context::{RenderContext, draw_error};

/// One step of a glyph's path, in canvas units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlyphStep {
    /// Start a new open figure.
    Move(f32, f32),
    Line(f32, f32),
    /// An arc to a point on a circle of `radius`.
    Arc {
        x: f32,
        y: f32,
        radius: f32,
        clockwise: bool,
        large: bool,
    },
    /// Close the current figure.
    Close,
}

/// A glyph: path data on a `canvas`-unit square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub canvas: f32,
    pub steps: &'static [GlyphStep],
    /// A glyph drawn in its own colours, such as a logo, as filled parts;
    /// empty for a glyph drawn in the ink a call names.
    pub parts: &'static [GlyphPart],
}

/// One filled part of a glyph that keeps its own colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphPart {
    pub steps: &'static [GlyphStep],
    pub color: Color,
}

/// How a glyph's strokes end and meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphFinish {
    Round,
    Square,
}

impl RenderContext<'_> {
    /// Stroke `glyph` scaled to fill `bounds` (a square, snapped), at the
    /// frame's glyph weight.
    pub fn stroke_glyph(
        &mut self,
        glyph: &Glyph,
        bounds: LogicalRect,
        color: Color,
        finish: GlyphFinish,
    ) -> Result<(), Error> {
        let stroke = self.scale.glyph_stroke();
        self.stroke_glyph_at(glyph, bounds, color, finish, stroke)
    }

    /// Stroke `glyph` as `stroke_glyph` does, `stroke` DIPs wide instead of
    /// the frame's glyph weight: for glyphs that sit beside one-pixel drawings.
    pub fn stroke_glyph_at(
        &mut self,
        glyph: &Glyph,
        bounds: LogicalRect,
        color: Color,
        finish: GlyphFinish,
        stroke: f32,
    ) -> Result<(), Error> {
        if !glyph.parts.is_empty() {
            return self.fill_parts(glyph, bounds, color.alpha);
        }
        let brush = self.solid_brush(color)?;
        let style = match finish {
            GlyphFinish::Round => self.device.round_style().clone(),
            GlyphFinish::Square => self.device.glyph_style().clone(),
        };
        let path = self.glyph_path(glyph, bounds, D2D1_FIGURE_BEGIN_HOLLOW)?;
        // SAFETY: a closed path stroked on the bound context.
        unsafe { self.context.DrawGeometry(&path, &brush, stroke, &style) };
        Ok(())
    }

    /// Fill `glyph`'s figures, scaled to fill `bounds` (a square, snapped):
    /// the solid drawings of the set, such as a play triangle.
    pub fn fill_glyph(&mut self, glyph: &Glyph, bounds: LogicalRect, color: Color) -> Result<(), Error> {
        if !glyph.parts.is_empty() {
            return self.fill_parts(glyph, bounds, color.alpha);
        }
        let brush = self.solid_brush(color)?;
        let path = self.glyph_path(glyph, bounds, D2D1_FIGURE_BEGIN_FILLED)?;
        // SAFETY: a closed path filled on the bound context.
        unsafe { self.context.FillGeometry(&path, &brush, None) };
        Ok(())
    }

    /// Fill each of `glyph`'s parts in its own colour at `opacity`: whatever
    /// a call asks, a glyph with its own colours is never stroked or inked.
    fn fill_parts(&mut self, glyph: &Glyph, bounds: LogicalRect, opacity: f32) -> Result<(), Error> {
        for part in glyph.parts {
            let shape = Glyph {
                canvas: glyph.canvas,
                steps: part.steps,
                parts: &[],
            };
            let color = part.color.with_alpha(part.color.alpha * opacity);
            self.fill_glyph(&shape, bounds, color)?;
        }
        Ok(())
    }

    /// `glyph`'s path at `bounds`, its figures begun as `begin` says.
    fn glyph_path(
        &self,
        glyph: &Glyph,
        bounds: LogicalRect,
        begin: D2D1_FIGURE_BEGIN,
    ) -> Result<ID2D1PathGeometry1, Error> {
        let box_bounds = self.scale.snap_rect(bounds);
        let unit = box_bounds.width() / glyph.canvas;
        let point = |x: f32, y: f32| Vector2 {
            X: self.bar_origin.x + box_bounds.left + x * unit,
            Y: self.bar_origin.y + box_bounds.top + y * unit,
        };
        // SAFETY: a path built and closed here, on this thread's factory.
        unsafe {
            let path = self
                .device
                .factory()
                .CreatePathGeometry()
                .map_err(draw_error)?;
            let sink = path.Open().map_err(draw_error)?;
            let mut open = false;
            for step in glyph.steps {
                match *step {
                    GlyphStep::Move(x, y) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(point(x, y), begin);
                        open = true;
                    }
                    GlyphStep::Line(x, y) => sink.AddLine(point(x, y)),
                    GlyphStep::Arc {
                        x,
                        y,
                        radius,
                        clockwise,
                        large,
                    } => sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: point(x, y),
                        size: D2D_SIZE_F {
                            width: radius * unit,
                            height: radius * unit,
                        },
                        rotationAngle: 0.0,
                        sweepDirection: if clockwise {
                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                        } else {
                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                        },
                        arcSize: if large {
                            D2D1_ARC_SIZE_LARGE
                        } else {
                            D2D1_ARC_SIZE_SMALL
                        },
                    }),
                    GlyphStep::Close => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                        }
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close().map_err(draw_error)?;
            Ok(path)
        }
    }
}
