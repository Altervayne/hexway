//! A picture's drawing in its own coordinates, from its corner and at its
//! scale: filled and framed boxes, polygons, discs and lines, everything
//! Settings' pictures are made of.

// -- Crate Imports --
use super::scene::draw_app;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, OwnedPath, PathCap, PathFinish, PathJoin, RenderContext,
    Shape,
};

/// A box: left, top, width and height.
pub(in crate::ui::settings) type Area = (f32, f32, f32, f32);

const FINISH: PathFinish = PathFinish { cap: PathCap::Flat, join: PathJoin::Miter, miter_limit: 4.0 };

pub(in crate::ui::settings) struct Sketch<'context, 'frame> {
    pub(in crate::ui::settings) context: &'context mut RenderContext<'frame>,
    pub(in crate::ui::settings) corner: LogicalPoint,
    pub(in crate::ui::settings) scale: f32,
}

impl Sketch<'_, '_> {
    /// Where a point of the picture is in the window.
    pub(in crate::ui::settings) fn point(&self, (x, y): (f32, f32)) -> LogicalPoint {
        LogicalPoint { x: self.corner.x + x * self.scale, y: self.corner.y + y * self.scale }
    }

    /// Where a box of the picture is in the window.
    fn rect(&self, (x, y, width, height): Area) -> LogicalRect {
        let (first, last) = (self.point((x, y)), self.point((x + width.max(0.0), y + height.max(0.0))));
        LogicalRect { left: first.x, top: first.y, right: last.x, bottom: last.y }
    }

    /// The box as it fills: whole device pixels, never fewer than one.
    fn shown(&self, area: Area) -> LogicalRect {
        let scale = self.context.dpi_scale();
        let (snapped, pixel) = (scale.snap_rect(self.rect(area)), scale.device_pixel());
        LogicalRect {
            right: snapped.right.max(snapped.left + pixel),
            bottom: snapped.bottom.max(snapped.top + pixel),
            ..snapped
        }
    }

    fn shape(&self, bounds: LogicalRect, radius: f32) -> Shape {
        let radius = (radius * self.scale).min(bounds.width() / 2.0).min(bounds.height() / 2.0);
        if radius <= 0.0 { Shape::Rect(bounds) } else { Shape::RoundedRect { bounds, radius } }
    }

    pub(in crate::ui::settings) fn fill(&mut self, area: Area, radius: f32, color: Color) -> Result<(), RenderError> {
        if area.2 <= 0.0 || area.3 <= 0.0 {
            return Ok(());
        }
        let shape = self.shape(self.shown(area), radius);
        self.context.fill_shape(&shape, Fill::Solid(color))
    }

    /// A hairline just inside the box.
    pub(in crate::ui::settings) fn frame(&mut self, area: Area, radius: f32, color: Color) -> Result<(), RenderError> {
        let shape = self.shape(self.shown(area), radius);
        self.context.outline_shape(&shape, color)
    }

    /// Run `body` with drawing cut to the box.
    pub(in crate::ui::settings) fn clipped(
        &mut self,
        area: Area,
        body: impl FnOnce(&mut Sketch<'_, '_>) -> Result<(), RenderError>,
    ) -> Result<(), RenderError> {
        let (inside, corner, scale) = (self.rect(area), self.corner, self.scale);
        self.context.with_clip(inside, |context| body(&mut Sketch { context, corner, scale }))
    }

    /// A line `width` wide just inside the box.
    pub(in crate::ui::settings) fn edge(&mut self, area: Area, (radius, width): (f32, f32), color: Color) -> Result<(), RenderError> {
        let (x, y, wide, high) = area;
        let half = width / 2.0;
        let inside = self.rect((x + half, y + half, wide - width, high - width));
        let shape = self.shape(inside, radius);
        self.context.stroke_shape(&shape, width * self.scale, color)
    }

    fn path(&self, points: &[(f32, f32)]) -> OwnedPath {
        let mut path = OwnedPath::new();
        for (index, point) in points.iter().enumerate() {
            let at = self.point(*point);
            if index == 0 { path.move_to(at) } else { path.line_to(at) };
        }
        path.close();
        path
    }

    pub(in crate::ui::settings) fn polygon(&mut self, points: &[(f32, f32)], color: Color) -> Result<(), RenderError> {
        self.context.fill_path(&self.path(points), color)
    }

    pub(in crate::ui::settings) fn polygon_edge(&mut self, points: &[(f32, f32)], color: Color) -> Result<(), RenderError> {
        self.context.stroke_path(&self.path(points), 1.0, color, FINISH)
    }

    pub(in crate::ui::settings) fn disc(&mut self, (x, y): (f32, f32), radius: f32, color: Color) -> Result<(), RenderError> {
        self.fill((x - radius, y - radius, radius * 2.0, radius * 2.0), radius, color)
    }

    pub(in crate::ui::settings) fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) -> Result<(), RenderError> {
        let (from, to) = (self.point(from), self.point(to));
        self.context.draw_line(from, to, width, color)
    }

    /// App `index` in a square `side` wide: whole pixels, the same for each.
    pub(in crate::ui::settings) fn app(&mut self, index: usize, (x, y): (f32, f32), side: f32) -> Result<(), RenderError> {
        let (at, scale) = (self.point((x, y)), self.context.dpi_scale());
        let (left, top) = (scale.snap(at.x), scale.snap(at.y));
        let side = scale.snap(side * self.scale);
        let bounds = LogicalRect { left, top, right: left + side, bottom: top + side };
        draw_app(self.context, index, bounds)
    }
}
