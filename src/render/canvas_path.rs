//! Paths built at run time for the document canvas: figures of lines,
//! quadratic and cubic curves and elliptical arcs, held as plain steps so
//! `ui` can build them with no windows-rs type, and turned into a geometry
//! of the device's factory when drawn. The stroke finish (caps, joins, the
//! miter limit) lives here too, as the stroke style it becomes.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_FLAT,
    D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_SQUARE, D2D1_DASH_STYLE_SOLID, D2D1_LINE_JOIN_BEVEL,
    D2D1_LINE_JOIN_MITER_OR_BEVEL, D2D1_LINE_JOIN_ROUND, D2D1_QUADRATIC_BEZIER_SEGMENT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, ID2D1Factory1,
    ID2D1PathGeometry1, ID2D1StrokeStyle1,
};
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::geometry::{LogicalPoint, LogicalSize};
use super::render_context::draw_error;

/// How a stroke's open ends are cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathCap {
    Flat,
    Square,
    Round,
}

/// How a stroke turns a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathJoin {
    /// Mitred up to the finish's limit, bevelled past it.
    Miter,
    #[cfg_attr(not(test), expect(dead_code, reason = "no mark has a bevelled corner"))]
    Bevel,
    Round,
}

/// A stroke's ends and corners. `miter_limit` is in half stroke widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathFinish {
    pub cap: PathCap,
    pub join: PathJoin,
    pub miter_limit: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PathStep {
    Move(LogicalPoint),
    Line(LogicalPoint),
    Quad { control: LogicalPoint, to: LogicalPoint },
    Cubic { first: LogicalPoint, second: LogicalPoint, to: LogicalPoint },
    Arc { to: LogicalPoint, radii: LogicalSize, rotation: f32, clockwise: bool, large: bool },
    Close,
}

/// A path in document units. A drawing step with no figure open starts one at
/// the current point: the last point drawn to, or, after a close, the start
/// of the figure it closed, as SVG has it. Before any step it is `0,0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnedPath {
    steps: Vec<PathStep>,
}

impl OwnedPath {
    pub fn new() -> OwnedPath {
        OwnedPath::default()
    }

    /// Start a new figure at `point`, leaving the one before open.
    pub fn move_to(&mut self, point: LogicalPoint) -> &mut OwnedPath {
        self.push(PathStep::Move(point))
    }

    pub fn line_to(&mut self, point: LogicalPoint) -> &mut OwnedPath {
        self.push(PathStep::Line(point))
    }

    pub fn quad_to(&mut self, control: LogicalPoint, to: LogicalPoint) -> &mut OwnedPath {
        self.push(PathStep::Quad { control, to })
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no mark is drawn with a cubic curve"))]
    pub fn cubic_to(&mut self, first: LogicalPoint, second: LogicalPoint, to: LogicalPoint) -> &mut OwnedPath {
        self.push(PathStep::Cubic { first, second, to })
    }

    /// An arc to `to` along an ellipse of `radii`, turned `rotation` degrees.
    #[cfg_attr(not(test), expect(dead_code, reason = "no mark is drawn with an arc"))]
    pub fn arc_to(
        &mut self,
        to: LogicalPoint,
        radii: LogicalSize,
        rotation: f32,
        clockwise: bool,
        large: bool,
    ) -> &mut OwnedPath {
        self.push(PathStep::Arc { to, radii, rotation, clockwise, large })
    }

    /// Close the current figure back to its start.
    pub fn close(&mut self) -> &mut OwnedPath {
        self.push(PathStep::Close)
    }

    fn push(&mut self, step: PathStep) -> &mut OwnedPath {
        self.steps.push(step);
        self
    }

    /// The path as a geometry of `factory`. Every figure is begun filled, so
    /// one geometry serves a fill and a stroke alike.
    pub(super) fn geometry(&self, factory: &ID2D1Factory1) -> Result<ID2D1PathGeometry1, Error> {
        let vector = |point: LogicalPoint| Vector2 { X: point.x, Y: point.y };
        // SAFETY: a path built and closed here, on this thread's factory; the
        // segments are plain values read during each call.
        unsafe {
            let path = factory.CreatePathGeometry().map_err(draw_error)?;
            let sink = path.Open().map_err(draw_error)?;
            let mut open = false;
            let mut last = LogicalPoint { x: 0.0, y: 0.0 };
            let mut figure_start = last;
            for step in &self.steps {
                if !open && !matches!(step, PathStep::Move(_) | PathStep::Close) {
                    sink.BeginFigure(vector(last), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                    figure_start = last;
                }
                match *step {
                    PathStep::Move(point) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(vector(point), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                        last = point;
                        figure_start = point;
                    }
                    PathStep::Line(point) => {
                        sink.AddLine(vector(point));
                        last = point;
                    }
                    PathStep::Quad { control, to } => {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: vector(control),
                            point2: vector(to),
                        });
                        last = to;
                    }
                    PathStep::Cubic { first, second, to } => {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: vector(first),
                            point2: vector(second),
                            point3: vector(to),
                        });
                        last = to;
                    }
                    PathStep::Arc { to, radii, rotation, clockwise, large } => {
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: vector(to),
                            size: D2D_SIZE_F { width: radii.width, height: radii.height },
                            rotationAngle: rotation,
                            sweepDirection: if clockwise {
                                D2D1_SWEEP_DIRECTION_CLOCKWISE
                            } else {
                                D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                            },
                            arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                        });
                        last = to;
                    }
                    PathStep::Close => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                            last = figure_start;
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

/// A solid stroke style for `finish`, scaled with the transform, so a width
/// in document units holds at every zoom.
pub(super) fn stroke_style(factory: &ID2D1Factory1, finish: PathFinish) -> Result<ID2D1StrokeStyle1, Error> {
    let cap = match finish.cap {
        PathCap::Flat => D2D1_CAP_STYLE_FLAT,
        PathCap::Square => D2D1_CAP_STYLE_SQUARE,
        PathCap::Round => D2D1_CAP_STYLE_ROUND,
    };
    let join = match finish.join {
        PathJoin::Miter => D2D1_LINE_JOIN_MITER_OR_BEVEL,
        PathJoin::Bevel => D2D1_LINE_JOIN_BEVEL,
        PathJoin::Round => D2D1_LINE_JOIN_ROUND,
    };
    let properties = D2D1_STROKE_STYLE_PROPERTIES1 {
        startCap: cap,
        endCap: cap,
        dashCap: cap,
        lineJoin: join,
        miterLimit: finish.miter_limit.max(1.0),
        dashStyle: D2D1_DASH_STYLE_SOLID,
        dashOffset: 0.0,
        transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    };
    // SAFETY: a plain resource from a valid factory; no dashes.
    unsafe { factory.CreateStrokeStyle(&properties, None) }.map_err(draw_error)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::OwnedPath;
    use crate::render::{Color, LogicalPoint, RenderDevice};

    fn point(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    #[test]
    fn after_a_close_the_next_figure_starts_where_the_closed_one_began() {
        let device = RenderDevice::new().expect("a render device");
        let mut path = OwnedPath::new();
        path.move_to(point(2.0, 2.0)).line_to(point(6.0, 2.0)).line_to(point(6.0, 6.0)).close();
        // No move: this figure starts at (2, 2), not at (6, 6) where the
        // closed one was last drawn to.
        path.line_to(point(2.0, 10.0)).line_to(point(0.0, 10.0));
        let white = Color::from_rgb8(255, 255, 255);
        let drawn = device.draw_pixels(12, 96, |context| context.fill_path(&path, white)).expect("drawn");
        let alpha = |x: usize, y: usize| drawn.bytes()[(y * 12 + x) * 4 + 3];
        assert_eq!(alpha(4, 3), 255, "inside the closed triangle");
        assert_eq!(alpha(1, 8), 255, "inside (2, 2), (2, 10), (0, 10)");
        assert_eq!(alpha(3, 8), 0, "outside it, inside (6, 6), (2, 10), (0, 10)");
    }
}
