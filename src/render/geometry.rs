//! Logical geometry in device-independent pixels (DIPs). The UI lays out and
//! draws in these; physical pixels live only at the platform boundary. The
//! conversion is per-monitor: `scale = dpi / 96`.

/// Dots per inch at 100 % scale: 96 DIPs span one inch, so 1 DIP == 1 px there.
const STANDARD_DOTS_PER_INCH: f32 = 96.0;

// ################
// # Logical size #
// ################

/// A size in logical pixels (DIPs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalSize {
    pub width: f32,
    pub height: f32,
}

// #################
// # Logical point #
// #################

/// A point in logical pixels (DIPs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalPoint {
    pub x: f32,
    pub y: f32,
}

// #####################
// # Logical rectangle #
// #####################

/// A rectangle in logical pixels (DIPs), stored as edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogicalRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl LogicalRect {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// Whether `point` falls inside the rectangle, using half-open intervals
    /// (`left <= x < right`, `top <= y < bottom`). The half-open edges keep two
    /// rectangles that share an edge from both claiming a point on it, so a
    /// hit-test scan never double-counts.
    pub fn contains(&self, point: LogicalPoint) -> bool {
        point.x >= self.left
            && point.x < self.right
            && point.y >= self.top
            && point.y < self.bottom
    }
}

// #############
// # DPI scale #
// #############

/// The per-monitor scale factor that bridges logical DIPs and physical pixels:
/// `physical = logical * factor`, `logical = physical / factor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DpiScale {
    factor: f32,
}

impl DpiScale {
    /// Build the scale from a raw monitor DPI (dots per inch); 96 dpi -> 1.0.
    pub fn from_dots_per_inch(dots_per_inch: u32) -> Self {
        Self {
            factor: dots_per_inch as f32 / STANDARD_DOTS_PER_INCH,
        }
    }

    /// The scale of a scene drawn `factor` times its size at this one.
    pub fn reduced(self, factor: f32) -> Self {
        Self { factor: self.factor * factor }
    }

    /// Convert a logical length (DIPs) to physical pixels, rounded to the nearest.
    pub fn logical_to_physical(self, logical: f32) -> i32 {
        (logical * self.factor).round() as i32
    }

    /// Convert a physical length (pixels) to logical DIPs.
    pub fn physical_to_logical(self, physical: i32) -> f32 {
        physical as f32 / self.factor
    }
}

// ##############
// # Pixel grid #
// ##############

// The device-pixel snapping the bar's primitives draw on. The band window sits
// at whole physical pixels and the compositor's atlas offset is whole physical
// pixels, so snapping bar-local DIPs to the device grid is device snapping.
impl DpiScale {
    /// One device pixel, in DIPs (0.8 at 125 percent).
    pub fn device_pixel(self) -> f32 {
        1.0 / self.factor
    }

    /// The nearest device-pixel boundary, in DIPs.
    pub fn snap(self, logical: f32) -> f32 {
        (logical * self.factor).round() / self.factor
    }

    /// The origin snapped and the size rounded to whole device pixels, so equal
    /// sizes stay equal wherever they sit.
    pub fn snap_rect(self, rect: LogicalRect) -> LogicalRect {
        let left = self.snap(rect.left);
        let top = self.snap(rect.top);
        LogicalRect {
            left,
            top,
            right: left + self.snap(rect.width()),
            bottom: top + self.snap(rect.height()),
        }
    }

    /// The glyph stroke: one and a half device pixels at 100 percent, rounded to
    /// whole device pixels and never under one, in DIPs.
    pub fn glyph_stroke(self) -> f32 {
        (1.5 * self.factor).round().max(1.0) / self.factor
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DpiScale, LogicalRect};

    // 100, 125, 150, 175, 200, 225, and 250 percent.
    const SCALES: [u32; 7] = [96, 120, 144, 168, 192, 216, 240];

    fn is_whole(physical: f32) -> bool {
        (physical - physical.round()).abs() < 1e-4
    }

    #[test]
    fn a_device_pixel_is_one_physical_pixel_at_every_scale() {
        for dpi in SCALES {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let factor = dpi as f32 / 96.0;
            assert!((scale.device_pixel() * factor - 1.0).abs() < 1e-5, "{dpi}");
        }
        assert!((DpiScale::from_dots_per_inch(120).device_pixel() - 0.8).abs() < 1e-6);
    }

    #[test]
    fn snapped_values_land_on_physical_pixel_boundaries() {
        for dpi in SCALES {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let factor = dpi as f32 / 96.0;
            for logical in [0.0, 2.0, 6.0, 7.3, 40.5, 1000.25] {
                let snapped = scale.snap(logical);
                assert!(is_whole(snapped * factor), "{dpi} {logical}");
                assert!((snapped - logical).abs() <= scale.device_pixel() / 2.0 + 1e-4);
            }
        }
    }

    #[test]
    fn snapped_rects_keep_equal_sizes_equal() {
        let scale = DpiScale::from_dots_per_inch(120);
        let first = scale.snap_rect(LogicalRect {
            left: 6.0,
            top: 6.0,
            right: 46.0,
            bottom: 46.0,
        });
        let second = scale.snap_rect(LogicalRect {
            left: 50.6,
            top: 7.0,
            right: 90.6,
            bottom: 47.0,
        });
        assert!((first.width() - second.width()).abs() < 1e-4);
        assert!((first.height() - second.height()).abs() < 1e-4);
        for value in [first.left, first.top, first.right, second.left, second.bottom] {
            assert!(is_whole(value * 1.25), "{value}");
        }
        let hairline = scale.snap_rect(LogicalRect {
            left: 3.3,
            top: 0.0,
            right: 3.3 + scale.device_pixel(),
            bottom: 1.0,
        });
        assert!((hairline.width() * 1.25 - 1.0).abs() < 1e-4);
    }

    #[test]
    fn the_glyph_stroke_is_whole_device_pixels_and_at_least_one() {
        let expected_pixels = [2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0];
        for (dpi, pixels) in SCALES.into_iter().zip(expected_pixels) {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let physical = scale.glyph_stroke() * dpi as f32 / 96.0;
            assert!((physical - pixels).abs() < 1e-4, "{dpi}: {physical}");
        }
    }
}
