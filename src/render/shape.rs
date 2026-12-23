//! The shapes the bar and Start draw: rects, rounded rects, hexagons and
//! chamfers, how they fill, and the shadow an island casts. Pure data with no
//! windows-rs type, so `ui` builds them; the render context turns each into a
//! cached path geometry built at the origin and placed by a translation.

// -- Crate Imports --
use super::color::Color;
use super::geometry::{LogicalPoint, LogicalRect};

// #########
// # Shape #
// #########

/// Which way a hexagon's points face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeAxis {
    /// Points at the left and right, flat top and bottom.
    Horizontal,
    /// Points at the top and bottom, flat sides.
    Vertical,
}

/// A shape in bar-local DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rect(LogicalRect),
    RoundedRect {
        bounds: LogicalRect,
        radius: f32,
    },
    /// Pointed ends of `point_depth` on `axis`, flat sides along it.
    Hexagon {
        bounds: LogicalRect,
        point_depth: f32,
        axis: ShapeAxis,
    },
    /// A `Hexagon` with each corner rounded: the outline leaves an edge
    /// `corner` short of the point and curves through it to the next edge.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing opens a ring yet"))]
    RoundedHexagon {
        bounds: LogicalRect,
        point_depth: f32,
        axis: ShapeAxis,
        corner: f32,
    },
    /// 45-degree cuts of `cut` on the top-left and bottom-right corners only.
    Chamfer {
        bounds: LogicalRect,
        cut: f32,
    },
    /// A plate whose leading end is a point `point_depth` deep.
    LeadingPoint {
        bounds: LogicalRect,
        point_depth: f32,
    },
}

impl Shape {
    pub fn bounds(&self) -> LogicalRect {
        match *self {
            Shape::Rect(bounds)
            | Shape::RoundedRect { bounds, .. }
            | Shape::Hexagon { bounds, .. }
            | Shape::RoundedHexagon { bounds, .. }
            | Shape::Chamfer { bounds, .. }
            | Shape::LeadingPoint { bounds, .. } => bounds,
        }
    }

    /// The same shape over other bounds.
    pub(super) fn with_bounds(&self, bounds: LogicalRect) -> Shape {
        match *self {
            Shape::Rect(_) => Shape::Rect(bounds),
            Shape::RoundedRect { radius, .. } => Shape::RoundedRect { bounds, radius },
            Shape::Hexagon {
                point_depth, axis, ..
            } => Shape::Hexagon {
                bounds,
                point_depth,
                axis,
            },
            Shape::RoundedHexagon {
                point_depth,
                axis,
                corner,
                ..
            } => Shape::RoundedHexagon {
                bounds,
                point_depth,
                axis,
                corner,
            },
            Shape::Chamfer { cut, .. } => Shape::Chamfer { bounds, cut },
            Shape::LeadingPoint { point_depth, .. } => Shape::LeadingPoint {
                bounds,
                point_depth,
            },
        }
    }

    /// The shape pulled in by `amount` on every side, its corners shrunk with
    /// it, so a stroke centred on the result stays inside the original.
    pub(super) fn inset(&self, amount: f32) -> Shape {
        let bounds = self.bounds();
        let inset_bounds = LogicalRect {
            left: bounds.left + amount,
            top: bounds.top + amount,
            right: bounds.right - amount,
            bottom: bounds.bottom - amount,
        };
        match *self {
            Shape::RoundedRect { radius, .. } => Shape::RoundedRect {
                bounds: inset_bounds,
                radius: (radius - amount).max(0.0),
            },
            _ => self.with_bounds(inset_bounds),
        }
    }

    /// The outline of a polygonal shape built at the origin, `width` by
    /// `height`, clockwise from the top-left. `None` for a rounded shape, whose
    /// curves are not a polygon.
    pub(super) fn polygon_at_origin(&self, width: f32, height: f32) -> Option<Vec<LogicalPoint>> {
        let point = |x: f32, y: f32| LogicalPoint { x, y };
        match *self {
            Shape::Rect(_) => Some(vec![
                point(0.0, 0.0),
                point(width, 0.0),
                point(width, height),
                point(0.0, height),
            ]),
            Shape::RoundedRect { .. } | Shape::RoundedHexagon { .. } => None,
            Shape::Hexagon {
                point_depth,
                axis: ShapeAxis::Horizontal,
                ..
            } => {
                let depth = point_depth.min(width / 2.0);
                Some(vec![
                    point(depth, 0.0),
                    point(width - depth, 0.0),
                    point(width, height / 2.0),
                    point(width - depth, height),
                    point(depth, height),
                    point(0.0, height / 2.0),
                ])
            }
            Shape::Hexagon {
                point_depth,
                axis: ShapeAxis::Vertical,
                ..
            } => {
                let depth = point_depth.min(height / 2.0);
                Some(vec![
                    point(width / 2.0, 0.0),
                    point(width, depth),
                    point(width, height - depth),
                    point(width / 2.0, height),
                    point(0.0, height - depth),
                    point(0.0, depth),
                ])
            }
            Shape::Chamfer { cut, .. } => {
                let cut = cut.min(width / 2.0).min(height / 2.0);
                Some(vec![
                    point(cut, 0.0),
                    point(width, 0.0),
                    point(width, height - cut),
                    point(width - cut, height),
                    point(0.0, height),
                    point(0.0, cut),
                ])
            }
            Shape::LeadingPoint { point_depth, .. } => {
                let depth = point_depth.min(width);
                Some(vec![
                    point(depth, 0.0),
                    point(width, 0.0),
                    point(width, height),
                    point(depth, height),
                    point(0.0, height / 2.0),
                ])
            }
        }
    }

    /// The corners of a rounded hexagon built at the origin, `width` by
    /// `height`, clockwise: for each, where the curve starts, the point it
    /// bends toward and where it ends. `None` for any other shape.
    pub(super) fn rounded_corners_at_origin(&self, width: f32, height: f32) -> Option<Vec<[LogicalPoint; 3]>> {
        let Shape::RoundedHexagon { bounds, point_depth, axis, corner } = *self else {
            return None;
        };
        let points = Shape::Hexagon { bounds, point_depth, axis }.polygon_at_origin(width, height)?;
        let count = points.len();
        let toward = |from: LogicalPoint, to: LogicalPoint| {
            let length = (to.x - from.x).hypot(to.y - from.y);
            // Half an edge at most, so two corners never cross.
            let share = if length > 0.0 { corner.min(length / 2.0) / length } else { 0.0 };
            LogicalPoint { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share }
        };
        Some(
            (0..count)
                .map(|index| {
                    let point = points[index];
                    let before = points[(index + count - 1) % count];
                    let after = points[(index + 1) % count];
                    [toward(point, before), point, toward(point, after)]
                })
                .collect(),
        )
    }
}

// ########
// # Fill #
// ########

/// How a shape is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// Top to bottom across the shape, whatever edge the bar sits on: light
    /// comes from above.
    VerticalGradient {
        top: Color,
        bottom: Color,
    },
    /// Left to right across the shape: a fade toward one side.
    HorizontalGradient {
        left: Color,
        right: Color,
    },
}

// ##########
// # Shadow #
// ##########

/// A soft shadow cast by a set of shapes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: LogicalPoint,
    /// The blur's extent in DIPs; the standard deviation is half of it.
    pub blur: f32,
    pub color: Color,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Shape, ShapeAxis};
    use crate::render::geometry::LogicalRect;

    const BOUNDS: LogicalRect = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 56.0,
        bottom: 40.0,
    };

    #[test]
    fn every_polygon_stays_inside_its_box() {
        let shapes = [
            Shape::Rect(BOUNDS),
            Shape::Hexagon {
                bounds: BOUNDS,
                point_depth: 12.0,
                axis: ShapeAxis::Horizontal,
            },
            Shape::Hexagon {
                bounds: BOUNDS,
                point_depth: 12.0,
                axis: ShapeAxis::Vertical,
            },
            Shape::Chamfer {
                bounds: BOUNDS,
                cut: 8.0,
            },
        ];
        for shape in shapes {
            let points = shape.polygon_at_origin(56.0, 40.0).expect("a polygon");
            for point in points {
                assert!((0.0..=56.0).contains(&point.x) && (0.0..=40.0).contains(&point.y));
            }
        }
    }

    #[test]
    fn a_horizontal_hexagon_points_at_its_ends_and_a_vertical_one_at_top_and_bottom() {
        let horizontal = Shape::Hexagon {
            bounds: BOUNDS,
            point_depth: 12.0,
            axis: ShapeAxis::Horizontal,
        }
        .polygon_at_origin(56.0, 40.0)
        .expect("a polygon");
        assert_eq!((horizontal[2].x, horizontal[2].y), (56.0, 20.0));
        assert_eq!((horizontal[5].x, horizontal[5].y), (0.0, 20.0));
        let vertical = Shape::Hexagon {
            bounds: BOUNDS,
            point_depth: 12.0,
            axis: ShapeAxis::Vertical,
        }
        .polygon_at_origin(48.0, 64.0)
        .expect("a polygon");
        assert_eq!((vertical[0].x, vertical[0].y), (24.0, 0.0));
        assert_eq!((vertical[3].x, vertical[3].y), (24.0, 64.0));
    }

    #[test]
    fn an_inset_rounded_rect_shrinks_its_radius_with_it() {
        let inset = Shape::RoundedRect {
            bounds: BOUNDS,
            radius: 12.0,
        }
        .inset(0.5);
        assert_eq!(
            inset,
            Shape::RoundedRect {
                bounds: LogicalRect {
                    left: 0.5,
                    top: 0.5,
                    right: 55.5,
                    bottom: 39.5,
                },
                radius: 11.5,
            }
        );
    }

    #[test]
    fn a_rounded_hexagon_curves_inside_its_box_from_edge_to_edge() {
        let shape = Shape::RoundedHexagon { bounds: BOUNDS, point_depth: 10.0, axis: ShapeAxis::Vertical, corner: 4.0 };
        assert_eq!(shape.polygon_at_origin(56.0, 40.0), None);
        let corners = shape.rounded_corners_at_origin(56.0, 40.0).expect("corners");
        assert_eq!(corners.len(), 6);
        for [start, point, end] in &corners {
            for at in [start, end] {
                assert!(((at.x - point.x).hypot(at.y - point.y) - 4.0).abs() < 1e-4);
                assert!((0.0..=56.0).contains(&at.x) && (0.0..=40.0).contains(&at.y));
            }
        }
        // A corner longer than half an edge stops half way.
        let wide = Shape::RoundedHexagon { bounds: BOUNDS, point_depth: 10.0, axis: ShapeAxis::Vertical, corner: 100.0 };
        let corners = wide.rounded_corners_at_origin(56.0, 40.0).expect("corners");
        assert_eq!((corners[1][2].x, corners[1][2].y), (56.0, 20.0));
        assert_eq!((corners[2][0].x, corners[2][0].y), (56.0, 20.0));
    }
}
