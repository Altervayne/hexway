//! Where a pixel of the desktop lands on an overlay. Each screen's frozen
//! frame is drawn one to one, so a frame pixel is one device pixel of its
//! overlay: a desktop pixel moves to the overlay by the screen's origin, and
//! to DIPs by its scale. Marks are laid out in these pixels, chrome in DIPs.

// -- Crate Imports --
use crate::render::{DpiScale, Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::screen_tools::{VirtualPoint, VirtualRect};

/// What draws part of a screen's frozen frame onto the overlay: the part, as
/// pixels of the frame from its top-left; the overlay DIPs where its first
/// pixel's corner lands; and the device pixels each frame pixel covers. The
/// frame lives on the render device under a key the application holds, so
/// `ui` is handed this instead.
pub type FrameDrawer<'a> =
    &'a mut dyn FnMut(&mut RenderContext<'_>, VirtualRect, LogicalPoint, u32) -> Result<(), RenderError>;

/// One overlay's pixels: its screen's top-left on the desktop and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct FrameSpace {
    origin: VirtualPoint,
    scale: DpiScale,
}

impl FrameSpace {
    pub(in crate::ui) fn new(origin: VirtualPoint, scale: DpiScale) -> FrameSpace {
        FrameSpace { origin, scale }
    }

    /// One device pixel, in DIPs.
    pub(in crate::ui) fn pixel(self) -> f32 {
        self.scale.device_pixel()
    }

    /// `dips` as a whole number of device pixels.
    pub(in crate::ui) fn pixels_of(self, dips: f32) -> i32 {
        self.scale.logical_to_physical(dips)
    }

    /// The desktop pixels `left` to `right` and `top` to `bottom`, right and
    /// bottom exclusive, as the overlay's DIPs.
    pub(in crate::ui) fn rect(self, left: i32, top: i32, right: i32, bottom: i32) -> LogicalRect {
        let corner = self.corner(VirtualPoint { x: left, y: top });
        let pixel = self.pixel();
        LogicalRect {
            left: corner.x,
            top: corner.y,
            right: corner.x + (right - left) as f32 * pixel,
            bottom: corner.y + (bottom - top) as f32 * pixel,
        }
    }

    /// `point` in the overlay's own pixels, from its top-left.
    pub(in crate::ui) fn local(self, point: VirtualPoint) -> (i32, i32) {
        (point.x - self.origin.x, point.y - self.origin.y)
    }

    /// The overlay's own pixels `left` to `right` and `top` to `bottom`,
    /// right and bottom exclusive, as DIPs.
    pub(in crate::ui) fn local_rect(self, left: i32, top: i32, right: i32, bottom: i32) -> LogicalRect {
        let dips = |pixels: i32| self.scale.physical_to_logical(pixels);
        LogicalRect { left: dips(left), top: dips(top), right: dips(right), bottom: dips(bottom) }
    }

    /// The top-left corner of the desktop pixel at `point`, in DIPs.
    pub(in crate::ui) fn corner(self, point: VirtualPoint) -> LogicalPoint {
        LogicalPoint {
            x: self.scale.physical_to_logical(point.x - self.origin.x),
            y: self.scale.physical_to_logical(point.y - self.origin.y),
        }
    }

    /// The centre of the desktop pixel at `point`, in DIPs.
    pub(in crate::ui) fn centre(self, point: VirtualPoint) -> LogicalPoint {
        let corner = self.corner(point);
        let half = self.pixel() / 2.0;
        LogicalPoint { x: corner.x + half, y: corner.y + half }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FrameSpace;
    use crate::render::{DpiScale, LogicalPoint, LogicalRect};
    use crate::screen_tools::VirtualPoint;

    #[test]
    fn a_desktop_pixel_lands_one_to_one_on_its_overlay_at_any_scale() {
        let left = FrameSpace::new(VirtualPoint { x: 0, y: 0 }, DpiScale::from_dots_per_inch(144));
        assert_eq!(left.corner(VirtualPoint { x: 30, y: 15 }), LogicalPoint { x: 20.0, y: 10.0 });
        assert_eq!(left.rect(30, 15, 33, 18), LogicalRect { left: 20.0, top: 10.0, right: 22.0, bottom: 12.0 });
        assert_eq!(left.pixels_of(8.0), 12, "8 DIP at 150 percent");
        let right = FrameSpace::new(VirtualPoint { x: 2880, y: 0 }, DpiScale::from_dots_per_inch(96));
        assert_eq!(right.corner(VirtualPoint { x: 2885, y: 7 }), LogicalPoint { x: 5.0, y: 7.0 }, "by its own origin");
        assert_eq!(right.centre(VirtualPoint { x: 2885, y: 7 }), LogicalPoint { x: 5.5, y: 7.5 });
        assert_eq!(right.pixel(), 1.0);
    }
}
