//! The path geometry behind each shape, built once at the origin for its kind
//! and size and placed by a translation at draw time. The cache is a short
//! list cleared when full. The stroke styles document paths draw with are kept
//! here too, by finish. Both belong to the factory that built them, so the
//! cache lives and dies with the device.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_ROUNDED_RECT, ID2D1Factory1, ID2D1Geometry, ID2D1StrokeStyle1,
};
use windows::core::Interface;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::canvas_path::{PathCap, PathFinish, PathJoin, stroke_style};
use super::device::hresult_code;
use super::geometry::LogicalPoint;
use super::shape::{Shape, ShapeAxis};

/// What makes two finishes share a stroke style: the miter limit as bits.
type FinishKey = (PathCap, PathJoin, u32);

/// The most geometries kept before the cache starts over.
const CACHE_CAPACITY: usize = 64;

/// Key lengths are kept in 1/64 DIP, finer than any device pixel.
const KEY_STEPS_PER_DIP: f32 = 64.0;

fn draw_error(error: windows::core::Error) -> Error {
    Error::DrawFailed(hresult_code(&error))
}

/// What makes two shapes share a geometry: kind, size, and corner parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShapeKey {
    kind: u8,
    width: i32,
    height: i32,
    parameter: i32,
    corner: i32,
}

impl ShapeKey {
    fn new(shape: &Shape, width: f32, height: f32) -> ShapeKey {
        let (kind, parameter) = match *shape {
            Shape::Rect(_) => (0, 0.0),
            Shape::RoundedRect { radius, .. } => (1, radius),
            Shape::Hexagon {
                point_depth,
                axis: ShapeAxis::Horizontal,
                ..
            } => (2, point_depth),
            Shape::Hexagon {
                point_depth,
                axis: ShapeAxis::Vertical,
                ..
            } => (3, point_depth),
            Shape::RoundedHexagon {
                point_depth,
                axis: ShapeAxis::Horizontal,
                ..
            } => (6, point_depth),
            Shape::RoundedHexagon {
                point_depth,
                axis: ShapeAxis::Vertical,
                ..
            } => (7, point_depth),
            Shape::Chamfer { cut, .. } => (4, cut),
            Shape::LeadingPoint { point_depth, .. } => (5, point_depth),
        };
        let steps = |value: f32| (value * KEY_STEPS_PER_DIP).round() as i32;
        let corner = match *shape {
            Shape::RoundedHexagon { corner, .. } => corner,
            _ => 0.0,
        };
        ShapeKey {
            kind,
            width: steps(width),
            height: steps(height),
            parameter: steps(parameter),
            corner: steps(corner),
        }
    }
}

// ###############
// # Shape cache #
// ###############

/// Built values by shape key, at most `CACHE_CAPACITY` of them.
struct KeyedCache<Value> {
    entries: Vec<(ShapeKey, Value)>,
}

impl<Value: Clone> KeyedCache<Value> {
    fn new() -> KeyedCache<Value> {
        KeyedCache {
            entries: Vec::new(),
        }
    }

    /// The value for `key`, built on first use. A build that fails stores
    /// nothing, and a full cache starts over before it stores.
    fn get_or_build(
        &mut self,
        key: ShapeKey,
        build: impl FnOnce() -> Result<Value, Error>,
    ) -> Result<Value, Error> {
        if let Some((_, value)) = self.entries.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(value.clone());
        }
        let value = build()?;
        if self.entries.len() >= CACHE_CAPACITY {
            self.entries.clear();
        }
        self.entries.push((key, value.clone()));
        Ok(value)
    }
}

pub(super) struct ShapeCache {
    geometries: KeyedCache<ID2D1Geometry>,
    /// A document's marks draw with a handful of finishes at most.
    strokes: Vec<(FinishKey, ID2D1StrokeStyle1)>,
}

impl ShapeCache {
    pub(super) fn new() -> ShapeCache {
        ShapeCache {
            geometries: KeyedCache::new(),
            strokes: Vec::new(),
        }
    }

    /// The stroke style for `finish`, built on first use; a full list starts
    /// over before it stores.
    pub(super) fn stroke_style(&mut self, factory: &ID2D1Factory1, finish: PathFinish) -> Result<ID2D1StrokeStyle1, Error> {
        let key = (finish.cap, finish.join, finish.miter_limit.to_bits());
        if let Some((_, style)) = self.strokes.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(style.clone());
        }
        let style = stroke_style(factory, finish)?;
        if self.strokes.len() >= CACHE_CAPACITY {
            self.strokes.clear();
        }
        self.strokes.push((key, style.clone()));
        Ok(style)
    }

    /// The geometry of `shape` at `width` by `height`, its top-left at the
    /// origin, built on first use.
    pub(super) fn geometry(
        &mut self,
        factory: &ID2D1Factory1,
        shape: &Shape,
        width: f32,
        height: f32,
    ) -> Result<ID2D1Geometry, Error> {
        self.geometries
            .get_or_build(ShapeKey::new(shape, width, height), || {
                build_geometry(factory, shape, width, height)
            })
    }
}

fn build_geometry(
    factory: &ID2D1Factory1,
    shape: &Shape,
    width: f32,
    height: f32,
) -> Result<ID2D1Geometry, Error> {
    if let Some(corners) = shape.rounded_corners_at_origin(width, height) {
        return rounded_path(factory, &corners);
    }
    let Some(points) = shape.polygon_at_origin(width, height) else {
        let radius = match *shape {
            Shape::RoundedRect { radius, .. } => radius.min(width / 2.0).min(height / 2.0),
            _ => 0.0,
        };
        let rounded = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: width,
                bottom: height,
            },
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: a plain geometry from a valid factory.
        let geometry =
            unsafe { factory.CreateRoundedRectangleGeometry(&rounded) }.map_err(draw_error)?;
        return geometry.cast().map_err(draw_error);
    };

    let vertices: Vec<Vector2> = points
        .iter()
        .map(|point| Vector2 {
            X: point.x,
            Y: point.y,
        })
        .collect();
    // SAFETY: a path geometry opened, filled with one closed figure, and closed
    // before anything draws it.
    unsafe {
        let path = factory.CreatePathGeometry().map_err(draw_error)?;
        let sink = path.Open().map_err(draw_error)?;
        sink.BeginFigure(vertices[0], D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&vertices[1..]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().map_err(draw_error)?;
        path.cast().map_err(draw_error)
    }
}

/// One closed figure of straight edges joined by a curve at each corner.
fn rounded_path(factory: &ID2D1Factory1, corners: &[[LogicalPoint; 3]]) -> Result<ID2D1Geometry, Error> {
    let vector = |point: LogicalPoint| Vector2 { X: point.x, Y: point.y };
    // SAFETY: a path geometry opened, filled with one closed figure of plain
    // values, and closed before anything draws it.
    unsafe {
        let path = factory.CreatePathGeometry().map_err(draw_error)?;
        let sink = path.Open().map_err(draw_error)?;
        sink.BeginFigure(vector(corners[0][0]), D2D1_FIGURE_BEGIN_FILLED);
        for (index, [start, point, end]) in corners.iter().enumerate() {
            if index > 0 {
                sink.AddLine(vector(*start));
            }
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: vector(*point),
                point2: vector(*end),
            });
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().map_err(draw_error)?;
        path.cast().map_err(draw_error)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CACHE_CAPACITY, KeyedCache, ShapeKey};
    use crate::render::Error;
    use crate::render::geometry::LogicalRect;
    use crate::render::shape::{Shape, ShapeAxis};

    const BOUNDS: LogicalRect = LogicalRect {
        left: 10.0,
        top: 20.0,
        right: 66.0,
        bottom: 60.0,
    };

    fn hexagon(axis: ShapeAxis, point_depth: f32) -> Shape {
        Shape::Hexagon {
            bounds: BOUNDS,
            point_depth,
            axis,
        }
    }

    #[test]
    fn a_key_names_kind_size_and_corner_but_never_position() {
        let here = ShapeKey::new(&hexagon(ShapeAxis::Horizontal, 12.0), 56.0, 40.0);
        let moved = Shape::Hexagon {
            bounds: LogicalRect {
                left: 500.0,
                ..BOUNDS
            },
            point_depth: 12.0,
            axis: ShapeAxis::Horizontal,
        };
        assert_eq!(here, ShapeKey::new(&moved, 56.0, 40.0));
        let others = [
            ShapeKey::new(&hexagon(ShapeAxis::Vertical, 12.0), 56.0, 40.0),
            ShapeKey::new(&hexagon(ShapeAxis::Horizontal, 11.0), 56.0, 40.0),
            ShapeKey::new(&hexagon(ShapeAxis::Horizontal, 12.0), 56.8, 40.0),
            ShapeKey::new(&hexagon(ShapeAxis::Horizontal, 12.0), 56.0, 39.2),
            ShapeKey::new(
                &Shape::Chamfer {
                    bounds: BOUNDS,
                    cut: 12.0,
                },
                56.0,
                40.0,
            ),
            ShapeKey::new(
                &Shape::RoundedRect {
                    bounds: BOUNDS,
                    radius: 12.0,
                },
                56.0,
                40.0,
            ),
            ShapeKey::new(&Shape::Rect(BOUNDS), 56.0, 40.0),
        ];
        for (index, key) in others.iter().enumerate() {
            assert_ne!(*key, here, "{index}");
            assert!(
                others[index + 1..].iter().all(|other| other != key),
                "{index}"
            );
        }
    }

    #[test]
    fn a_rounded_hexagon_is_keyed_by_its_corner_too() {
        let rounded = |corner| {
            let shape = Shape::RoundedHexagon { bounds: BOUNDS, point_depth: 12.0, axis: ShapeAxis::Horizontal, corner };
            ShapeKey::new(&shape, 56.0, 40.0)
        };
        assert_ne!(rounded(4.0), rounded(6.0));
        assert_ne!(rounded(0.0), ShapeKey::new(&hexagon(ShapeAxis::Horizontal, 12.0), 56.0, 40.0));
    }

    fn key(width: f32) -> ShapeKey {
        ShapeKey::new(&Shape::Rect(BOUNDS), width, 40.0)
    }

    #[test]
    fn a_stored_value_is_built_once() {
        let mut cache = KeyedCache::new();
        let mut builds = 0;
        for _ in 0..3 {
            let value = cache
                .get_or_build(key(10.0), || {
                    builds += 1;
                    Ok(7u32)
                })
                .expect("built");
            assert_eq!(value, 7);
        }
        assert_eq!(builds, 1);
        let failed = cache.get_or_build(key(11.0), || Err(Error::DrawFailed(1)));
        assert!(failed.is_err());
        assert_eq!(cache.entries.len(), 1);
    }

    #[test]
    fn a_finish_s_stroke_style_is_built_once_and_another_finish_gets_its_own() {
        use crate::render::RenderDevice;
        use crate::render::canvas_path::{PathCap, PathFinish, PathJoin};
        use windows::core::Interface;
        let device = RenderDevice::new().expect("a render device");
        let finish = PathFinish { cap: PathCap::Round, join: PathJoin::Round, miter_limit: 4.0 };
        let style = |finish| {
            device.shape_cache().borrow_mut().stroke_style(device.factory(), finish).expect("a style").as_raw()
        };
        assert_eq!(style(finish), style(finish), "the same style, from the cache");
        assert_ne!(style(finish), style(PathFinish { cap: PathCap::Square, ..finish }));
        assert_ne!(style(finish), style(PathFinish { miter_limit: 2.0, ..finish }));
    }

    #[test]
    fn a_full_cache_starts_over_before_it_stores() {
        let mut cache = KeyedCache::new();
        for index in 0..CACHE_CAPACITY {
            cache
                .get_or_build(key(index as f32), || Ok(index))
                .expect("built");
        }
        assert_eq!(cache.entries.len(), CACHE_CAPACITY);
        assert_eq!(CACHE_CAPACITY, 64);
        cache.get_or_build(key(1000.0), || Ok(1000)).expect("built");
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.entries[0].1, 1000);
    }
}
