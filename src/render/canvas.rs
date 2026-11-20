//! Drawing in a document's own units: a scope that maps the document (an
//! image's pixels) onto the frame, and the primitives that draw in it. The
//! scope multiplies its mapping onto the transform in force and puts that
//! transform back after, so scopes nest. The document primitives never snap
//! to device pixels and never reset the transform; the bar's primitives do
//! both, so they belong outside a scope, never inside one.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{D2D1_ELLIPSE, ID2D1DeviceContext};
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::canvas_path::{OwnedPath, PathFinish};
use super::color::Color;
use super::geometry::{LogicalPoint, LogicalRect, LogicalSize};
use super::render_context::RenderContext;

const ZERO: LogicalPoint = LogicalPoint { x: 0.0, y: 0.0 };

/// Where a document lands in the frame: `origin` is where its point `0,0`
/// sits (bar-local DIPs) and `scale` is DIPs per document unit. The origin is
/// taken as given; a caller wanting whole device pixels snaps it first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DocumentView {
    pub origin: LogicalPoint,
    pub scale: f32,
}

impl DocumentView {
    /// One document unit to one DIP, from the frame's own origin: the view an
    /// export at 96 DPI draws under.
    #[cfg_attr(not(test), expect(dead_code, reason = "no export of a document is made yet"))]
    pub const IDENTITY: DocumentView = DocumentView { origin: ZERO, scale: 1.0 };
}

// ##################
// # Document scope #
// ##################

impl RenderContext<'_> {
    /// Run `paint` with document units mapped onto the frame by `view`, on top
    /// of the transform in force. Inside, the frame's origin is folded into the
    /// mapping. The transform and the origin come back even when `paint`
    /// errors.
    pub fn with_document(
        &mut self,
        view: DocumentView,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let previous = self.current_transform();
        let placing = Matrix3x2::scale(view.scale, view.scale)
            * Matrix3x2::translation(self.bar_origin.x + view.origin.x, self.bar_origin.y + view.origin.y);
        // SAFETY: a transform on the bound device context, put back below.
        unsafe { self.context.SetTransform(&(placing * previous)) };
        let bar_origin = std::mem::replace(&mut self.bar_origin, ZERO);
        let paint_result = paint(self);
        self.bar_origin = bar_origin;
        // SAFETY: restores the transform the scope found, even on a paint error.
        unsafe { self.context.SetTransform(&previous) };
        paint_result
    }

    /// Stroke `path` `width` document units wide, centred on it, unsnapped.
    pub fn stroke_path(&mut self, path: &OwnedPath, width: f32, color: Color, finish: PathFinish) -> Result<(), Error> {
        let geometry = path.geometry(self.device.factory())?;
        let style = self.device.shape_cache().borrow_mut().stroke_style(self.device.factory(), finish)?;
        let brush = self.solid_brush(color)?;
        self.at_origin(|context| {
            // SAFETY: a stroke of a closed geometry on the bound device context.
            unsafe { context.DrawGeometry(&geometry, &brush, width, &style) }
        });
        Ok(())
    }

    /// Fill `path`'s figures, an open one as if closed, unsnapped.
    pub fn fill_path(&mut self, path: &OwnedPath, color: Color) -> Result<(), Error> {
        let geometry = path.geometry(self.device.factory())?;
        let brush = self.solid_brush(color)?;
        self.at_origin(|context| {
            // SAFETY: a fill of a closed geometry on the bound device context.
            unsafe { context.FillGeometry(&geometry, &brush, None) }
        });
        Ok(())
    }

    /// Stroke the ellipse of `radii` about `center`, `width` units wide.
    pub fn stroke_ellipse(
        &mut self,
        center: LogicalPoint,
        radii: LogicalSize,
        width: f32,
        color: Color,
    ) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let ellipse = ellipse(center, radii);
        let style = self.device.glyph_style().clone();
        self.at_origin(|context| {
            // SAFETY: a stroke on the bound device context.
            unsafe { context.DrawEllipse(&ellipse, &brush, width, &style) }
        });
        Ok(())
    }

    pub fn fill_ellipse(&mut self, center: LogicalPoint, radii: LogicalSize, color: Color) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let ellipse = ellipse(center, radii);
        self.at_origin(|context| {
            // SAFETY: a fill on the bound device context.
            unsafe { context.FillEllipse(&ellipse, &brush) }
        });
        Ok(())
    }

    /// Fill `bounds` with `color`, unsnapped: an edge inside a device pixel
    /// covers part of it.
    pub fn fill_rectangle(&mut self, bounds: LogicalRect, color: Color) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let rectangle = D2D_RECT_F { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom };
        self.at_origin(|context| {
            // SAFETY: a fill on the bound device context.
            unsafe { context.FillRectangle(&rectangle, &brush) }
        });
        Ok(())
    }

    /// The transform in force on the device context.
    fn current_transform(&self) -> Matrix3x2 {
        let mut transform = Matrix3x2::identity();
        // SAFETY: reads the bound device context's transform into a local.
        unsafe { self.context.GetTransform(&mut transform) };
        transform
    }

    /// Run `draw` with the frame's origin folded into the transform, so a
    /// document primitive drawn outside a scope lands where one inside an
    /// identity scope would. Inside a scope the origin is already folded in.
    fn at_origin(&self, draw: impl FnOnce(&ID2D1DeviceContext)) {
        if self.bar_origin == ZERO {
            draw(self.context);
            return;
        }
        let previous = self.current_transform();
        let shifted = Matrix3x2::translation(self.bar_origin.x, self.bar_origin.y) * previous;
        // SAFETY: a transform on the bound device context, put back at once.
        unsafe { self.context.SetTransform(&shifted) };
        draw(self.context);
        // SAFETY: restores the transform found above.
        unsafe { self.context.SetTransform(&previous) };
    }
}

fn ellipse(center: LogicalPoint, radii: LogicalSize) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: Vector2 { X: center.x, Y: center.y },
        radiusX: radii.width,
        radiusY: radii.height,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::DocumentView;
    use crate::platform::ImagePixels;
    use crate::render::canvas_path::{OwnedPath, PathCap, PathFinish, PathJoin};
    use crate::render::{Color, LogicalPoint, LogicalRect, LogicalSize, RenderDevice};

    const WHITE: Color = Color::from_rgb8(255, 255, 255);

    fn point(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    /// A closed square of `side` units from `left`, `top`.
    fn square(left: f32, top: f32, side: f32) -> OwnedPath {
        let mut path = OwnedPath::new();
        path.move_to(point(left, top))
            .line_to(point(left + side, top))
            .line_to(point(left + side, top + side))
            .line_to(point(left, top + side))
            .close();
        path
    }

    /// The alpha of each pixel, row by row.
    fn alphas(pixels: &ImagePixels) -> Vec<u8> {
        pixels.bytes().chunks_exact(4).map(|pixel| pixel[3]).collect()
    }

    /// Which pixels of a `side` square image are fully covered, as rows of
    /// `#` and `.`.
    fn coverage(pixels: &ImagePixels, side: usize) -> Vec<String> {
        alphas(pixels)
            .chunks(side)
            .map(|row| row.iter().map(|alpha| if *alpha == 255 { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn a_mark_in_a_zoomed_scope_keeps_the_zoom_and_the_bar_draws_at_identity_after_it() {
        let device = RenderDevice::new().expect("a render device");
        let view = DocumentView { origin: point(1.0, 1.0), scale: 2.0 };
        let drawn = device
            .draw_pixels(8, 96, |context| {
                context.with_document(view, |document| {
                    document.fill_path(&square(0.0, 0.0, 1.0), WHITE)?;
                    // A second mark is still zoomed: the first left the transform alone.
                    document.fill_path(&square(2.0, 2.0, 1.0), WHITE)
                })?;
                context.fill_rect(LogicalRect { left: 7.0, top: 0.0, right: 8.0, bottom: 1.0 }, WHITE)
            })
            .expect("drawn");
        let wanted = [
            ".......#", ".##.....", ".##.....", "........", "........", ".....##.", ".....##.", "........",
        ];
        assert_eq!(coverage(&drawn, 8), wanted);
    }

    #[test]
    fn scopes_multiply_onto_the_transform_in_force_and_restore_it() {
        let device = RenderDevice::new().expect("a render device");
        let outer = DocumentView { origin: point(2.0, 0.0), scale: 2.0 };
        let inner = DocumentView { origin: point(1.0, 1.0), scale: 2.0 };
        let drawn = device
            .draw_pixels(8, 96, |context| {
                context.with_document(outer, |document| {
                    // One unit at four times, from (2 + 1 x 2, 0 + 1 x 2).
                    document.with_document(inner, |nested| nested.fill_path(&square(0.0, 0.0, 1.0), WHITE))?;
                    // Back under the outer scope alone.
                    document.fill_path(&square(0.0, 3.0, 0.5), WHITE)
                })
            })
            .expect("drawn");
        let wanted = [
            "........", "........", "....####", "....####", "....####", "....####", "..#.....", "........",
        ];
        assert_eq!(coverage(&drawn, 8), wanted);
    }

    #[test]
    fn document_primitives_are_unsnapped_and_antialiased() {
        let device = RenderDevice::new().expect("a render device");
        let drawn = device
            .draw_pixels(4, 96, |context| {
                context.with_document(DocumentView::IDENTITY, |document| {
                    document.fill_path(&square(0.5, 0.5, 2.0), WHITE)
                })
            })
            .expect("drawn");
        let alphas = alphas(&drawn);
        assert_eq!(alphas[4 + 1], 255, "a whole pixel inside");
        assert!(alphas[0] > 0 && alphas[0] < 255, "the corner pixel is a quarter covered");
        assert!(alphas[1] > 0 && alphas[1] < 255, "the edge pixel is half covered");
        assert_eq!(alphas[3], 0, "nothing past the square");
    }

    #[test]
    fn caps_joins_curves_and_ellipses_draw_where_the_path_says() {
        let device = RenderDevice::new().expect("a render device");
        let finish = |cap| PathFinish { cap, join: PathJoin::Miter, miter_limit: 4.0 };
        let drawn = device
            .draw_pixels(32, 96, |context| {
                context.with_document(DocumentView::IDENTITY, |document| {
                    let mut line = OwnedPath::new();
                    line.move_to(point(4.0, 4.0)).line_to(point(12.0, 4.0));
                    document.stroke_path(&line, 4.0, WHITE, finish(PathCap::Flat))?;
                    let mut square_line = OwnedPath::new();
                    square_line.move_to(point(4.0, 12.0)).line_to(point(12.0, 12.0));
                    document.stroke_path(&square_line, 4.0, WHITE, finish(PathCap::Square))?;
                    let mut curves = OwnedPath::new();
                    curves
                        .move_to(point(18.0, 2.0))
                        .quad_to(point(30.0, 2.0), point(30.0, 8.0))
                        .cubic_to(point(30.0, 12.0), point(18.0, 12.0), point(18.0, 8.0))
                        .arc_to(point(18.0, 2.0), LogicalSize { width: 3.0, height: 3.0 }, 0.0, true, false)
                        .close();
                    document.fill_path(&curves, WHITE)?;
                    let radii = LogicalSize { width: 6.0, height: 4.0 };
                    document.fill_ellipse(point(8.0, 24.0), radii, WHITE)?;
                    document.stroke_ellipse(point(24.0, 24.0), radii, 1.0, WHITE)
                })
            })
            .expect("drawn");
        let alpha = |x: usize, y: usize| alphas(&drawn)[y * 32 + x];
        assert_eq!((alpha(3, 4), alpha(4, 4), alpha(11, 4), alpha(12, 4)), (0, 255, 255, 0), "flat ends at the points");
        assert_eq!((alpha(2, 12), alpha(13, 12)), (255, 255), "square ends half the width past them");
        assert_eq!(alpha(24, 6), 255, "inside the curved figure");
        assert_eq!(alpha(8, 24), 255, "the ellipse's centre is filled");
        assert_eq!(alpha(1, 24), 0, "nothing past the ellipse's side");
        assert_eq!(alpha(24, 24), 0, "a stroked ellipse leaves its centre");
        assert!(alpha(30, 24) > 0, "its outline is drawn");
    }

    #[test]
    fn a_mitred_corner_reaches_the_outer_point_and_a_bevelled_one_cuts_it() {
        let device = RenderDevice::new().expect("a render device");
        let mut corner = OwnedPath::new();
        corner.move_to(point(2.0, 10.0)).line_to(point(10.0, 10.0)).line_to(point(10.0, 2.0));
        let outer_corner = |join| {
            let finish = PathFinish { cap: PathCap::Flat, join, miter_limit: 4.0 };
            let drawn = device
                .draw_pixels(14, 96, |context| context.stroke_path(&corner, 4.0, WHITE, finish))
                .expect("drawn");
            alphas(&drawn)[11 * 14 + 11]
        };
        assert_eq!(outer_corner(PathJoin::Miter), 255);
        assert_eq!(outer_corner(PathJoin::Bevel), 0);
        let round = outer_corner(PathJoin::Round);
        assert!(round < 255, "a round corner falls short of the point: {round}");
    }

    #[test]
    fn outside_a_scope_document_primitives_follow_the_frame_s_origin() {
        let device = RenderDevice::new().expect("a render device");
        let drawn = device
            .draw_pixels(4, 96, |context| {
                context.with_viewport(
                    LogicalRect { left: 2.0, top: 2.0, right: 4.0, bottom: 4.0 },
                    point(0.0, 0.0),
                    |inside| inside.fill_path(&square(0.0, 0.0, 1.0), WHITE),
                )
            })
            .expect("drawn");
        assert_eq!(coverage(&drawn, 4), ["....", "....", "..#.", "...."]);
    }
}
