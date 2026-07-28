//! Logical geometry in device-independent pixels (DIPs). The UI lays out and
//! draws in these; physical pixels live only at the platform boundary. The
//! conversion is per-monitor: `scale = dpi / 96`.
#![expect(
    dead_code,
    reason = "the logical geometry is laid down here in M1 Task 1; it is first \
              consumed by the DPI-aware surface in M1 Task 3 and the layout in Task 5"
)]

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

// ###################
// # Logical rectangle #
// ###################

/// A rectangle in logical pixels (DIPs), stored as edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl LogicalRect {
    pub fn from_origin_size(origin: LogicalPoint, size: LogicalSize) -> Self {
        Self {
            left: origin.x,
            top: origin.y,
            right: origin.x + size.width,
            bottom: origin.y + size.height,
        }
    }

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
/// `physical = logical × factor`, `logical = physical / factor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DpiScale {
    factor: f32,
}

impl DpiScale {
    /// Build the scale from a raw monitor DPI (dots per inch); 96 dpi → 1.0.
    pub fn from_dots_per_inch(dots_per_inch: u32) -> Self {
        Self {
            factor: dots_per_inch as f32 / STANDARD_DOTS_PER_INCH,
        }
    }

    /// The raw factor (e.g. 1.5 at 144 dpi).
    pub fn factor(self) -> f32 {
        self.factor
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
