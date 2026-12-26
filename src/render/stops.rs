//! Light that runs through more than two colours along a shape: a wash at
//! the head of a plate, a line brightest in its middle, and the rim round a
//! plate, one stroke that changes from its top to its foot. A path takes them
//! between two places of the window, whatever its own box.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D1_GRADIENT_STOP;
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, ID2D1Brush, ID2D1RenderTarget,
};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::Error;
use super::canvas_path::OwnedPath;
use super::color::Color;
use super::render_context::{RenderContext, draw_error, to_direct2d_color};
use super::shape::{Shape, ShapeAxis};

/// A colour and where along the shape it is, 0 at its top or left and 1 at
/// its foot or right.
pub type Stop = (f32, Color);

/// A shape's own corner, the units its brush is in.
const ORIGIN: Vector2 = Vector2 { X: 0.0, Y: 0.0 };

fn ends(axis: ShapeAxis, (from, to): (f32, f32)) -> (Vector2, Vector2) {
    let at = |along: f32| match axis {
        ShapeAxis::Horizontal => Vector2 { X: along, Y: 0.0 },
        ShapeAxis::Vertical => Vector2 { X: 0.0, Y: along },
    };
    (at(from), at(to))
}

impl RenderContext<'_> {
    /// Fill `shape`, its box snapped to device pixels, through `stops` along
    /// `axis`.
    pub fn fill_shape_through(&mut self, shape: &Shape, axis: ShapeAxis, stops: &[Stop]) -> Result<(), Error> {
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let (geometry, transform) = self.place(&placed)?;
        let bounds = placed.bounds();
        let end = match axis {
            ShapeAxis::Horizontal => Vector2 { X: bounds.width(), Y: 0.0 },
            ShapeAxis::Vertical => Vector2 { X: 0.0, Y: bounds.height() },
        };
        let brush = self.stops_brush(stops, (ORIGIN, end))?;
        // SAFETY: a fill under the placing transform, reset to identity after.
        unsafe {
            self.context.SetTransform(&transform);
            self.context.FillGeometry(&geometry, &brush, None);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// Outline `shape` as `outline_shape` does, through `stops` from its top
    /// to its foot.
    pub fn rim_shape(&mut self, shape: &Shape, stops: &[Stop]) -> Result<(), Error> {
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds())).inset(self.scale.device_pixel() / 2.0);
        let (geometry, transform) = self.place(&placed)?;
        let brush = self.stops_brush(stops, (ORIGIN, Vector2 { X: 0.0, Y: placed.bounds().height() }))?;
        // SAFETY: a stroke under the placing transform, reset to identity
        // after.
        unsafe {
            self.context.SetTransform(&transform);
            self.context.DrawGeometry(&geometry, &brush, 1.0, self.device.hairline_style());
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// Fill `path`, unsnapped, through `stops` along `axis`, from the first of
    /// `between` to the second, in the path's own units.
    pub fn fill_path_through(&mut self, path: &OwnedPath, axis: ShapeAxis, between: (f32, f32), stops: &[Stop]) -> Result<(), Error> {
        let geometry = path.geometry(self.device.factory())?;
        let brush = self.stops_brush(stops, ends(axis, between))?;
        self.at_origin(|context| {
            // SAFETY: a fill of a closed geometry on the bound device context.
            unsafe { context.FillGeometry(&geometry, &brush, None) }
        });
        Ok(())
    }

    /// Stroke `path`, `width` wide and centred on it, through `stops` from the
    /// first of `between` to the second across the window.
    pub fn stroke_path_through(&mut self, path: &OwnedPath, width: f32, between: (f32, f32), stops: &[Stop]) -> Result<(), Error> {
        let geometry = path.geometry(self.device.factory())?;
        let brush = self.stops_brush(stops, ends(ShapeAxis::Horizontal, between))?;
        let style = self.device.glyph_style().clone();
        self.at_origin(|context| {
            // SAFETY: a stroke of a closed geometry on the bound device context.
            unsafe { context.DrawGeometry(&geometry, &brush, width, &style) }
        });
        Ok(())
    }

    /// A brush through `stops` from `start` to `end`.
    pub(super) fn stops_brush(&self, stops: &[Stop], (start, end): (Vector2, Vector2)) -> Result<ID2D1Brush, Error> {
        let stops: Vec<D2D1_GRADIENT_STOP> =
            stops.iter().map(|(position, color)| D2D1_GRADIENT_STOP { position: *position, color: to_direct2d_color(*color) }).collect();
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: start, endPoint: end };
        // SAFETY: a stop collection and a brush over it, both on the bound
        // device context.
        unsafe {
            let render_target: &ID2D1RenderTarget = self.context;
            let collection = render_target
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .map_err(draw_error)?;
            let brush = self.context.CreateLinearGradientBrush(&properties, None, &collection).map_err(draw_error)?;
            brush.cast().map_err(draw_error)
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, LogicalRect, RenderDevice, Shape, ShapeAxis};

    const SIDE: u32 = 40;
    const WHOLE: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 40.0, bottom: 40.0 };

    /// The alpha at each place of a frame `paint` draws.
    fn alphas(paint: impl FnOnce(&mut crate::render::RenderContext<'_>) -> Result<(), crate::render::Error>) -> impl Fn(usize, usize) -> u8 {
        let device = RenderDevice::new().expect("a render device");
        let drawn = device.draw_pixels(SIDE, 96, paint).expect("drawn");
        let bytes = drawn.bytes().to_vec();
        move |x, y| bytes[(y * SIDE as usize + x) * 4 + 3]
    }

    #[test]
    fn a_wash_fades_along_its_axis_and_is_gone_where_it_says() {
        let white = Color::from_rgb8(255, 255, 255);
        let stops = [(0.0, white), (0.5, white.with_alpha(0.0)), (1.0, white.with_alpha(0.0))];
        for (axis, turned) in [(ShapeAxis::Vertical, false), (ShapeAxis::Horizontal, true)] {
            let at = alphas(|context| context.fill_shape_through(&Shape::Rect(WHOLE), axis, &stops));
            let along = |place: usize| if turned { at(place, 20) } else { at(20, place) };
            assert!(along(0) > 240 && along(10) < along(0) && along(25) == 0, "{axis:?}: {} {} {}", along(0), along(10), along(25));
        }
    }

    #[test]
    fn a_rim_is_one_pixel_inside_the_edge_and_changes_from_top_to_foot() {
        let white = Color::from_rgb8(255, 255, 255);
        let shape = Shape::RoundedRect { bounds: WHOLE, radius: 8.0 };
        let at = alphas(|context| context.rim_shape(&shape, &[(0.0, white), (0.5, white.with_alpha(0.2)), (1.0, white.with_alpha(0.4))]));
        assert!(at(20, 0) > 240 && (40..=62).contains(&at(0, 20)) && (90..=110).contains(&at(20, 39)), "{} {} {}", at(20, 0), at(0, 20), at(20, 39));
        assert_eq!((at(20, 1), at(1, 20), at(20, 20)), (0, 0, 0), "nothing inside it");
    }
}
