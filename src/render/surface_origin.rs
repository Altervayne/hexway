//! Where a window's content sits on its surface, and the pointer mapped back
//! into the content's DIPs. A window taller than its content by a margin
//! that something hangs into (an avatar over Start's top edge) moves the
//! content's origin down by that margin: the base frame and every layer draw
//! and rest shifted by it, and the pointer comes back with it taken off, so
//! the content keeps its own coordinates, negative ones in the margin.

// -- Crate Imports --
use super::Error;
use super::geometry::{DpiScale, LogicalPoint};
use super::surface::WindowSurface;
use crate::platform::PhysicalPoint;

impl WindowSurface {
    /// Put the content's (0, 0) at `origin` on the window, in DIPs on whole
    /// device pixels. A new origin drops the layers, which the next scene
    /// builds again at their new places; the base follows at its next frame.
    pub fn set_content_origin(&mut self, origin: LogicalPoint) -> Result<(), Error> {
        if origin == self.content_origin {
            return Ok(());
        }
        self.content_origin = origin;
        self.release_layers()
    }

    /// Where the content's (0, 0) sits on the window, in DIPs.
    pub fn content_origin(&self) -> LogicalPoint {
        self.content_origin
    }

    /// Convert a pointer position in physical client pixels to the content's
    /// logical DIPs, the exact inverse of the placing a frame draws with: it
    /// divides by the surface's stored DPI and takes off the content origin,
    /// and adds nothing else.
    ///
    /// It must NOT add the atlas offset, even though a frame does. A frame
    /// offsets by the compositor's atlas position because it writes into a
    /// possibly-atlased backing texture; the OS delivers cursor coordinates in
    /// already-composited client space, where that offset is resolved away.
    /// That offset is usually `(0, 0)`, so adding it here would pass every test
    /// until the compositor atlases the surface, then silently mis-hit every
    /// widget.
    pub fn to_bar_local(&self, point: PhysicalPoint) -> LogicalPoint {
        content_point(point, self.dpi, self.content_origin)
    }

    /// The physical client pixel `point` of the content is on, the way back.
    pub fn to_client(&self, point: LogicalPoint) -> PhysicalPoint {
        client_point(point, self.dpi, self.content_origin)
    }
}

/// `point` in DIPs from the content `origin` as client pixels at `dpi`.
fn client_point(point: LogicalPoint, dpi: u32, origin: LogicalPoint) -> PhysicalPoint {
    let scale = DpiScale::from_dots_per_inch(dpi);
    PhysicalPoint { x: scale.logical_to_physical(point.x + origin.x), y: scale.logical_to_physical(point.y + origin.y) }
}

/// `point` in client pixels at `dpi` as DIPs from the content `origin`.
fn content_point(point: PhysicalPoint, dpi: u32, origin: LogicalPoint) -> LogicalPoint {
    let scale = DpiScale::from_dots_per_inch(dpi);
    LogicalPoint {
        x: scale.physical_to_logical(point.x) - origin.x,
        y: scale.physical_to_logical(point.y) - origin.y,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{client_point, content_point};
    use crate::platform::PhysicalPoint;
    use crate::render::{DpiScale, LogicalPoint};

    #[test]
    fn the_pointer_comes_back_in_the_contents_own_dips_at_every_scale() {
        for dpi in [96, 120, 144, 168] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let origin = LogicalPoint { x: 0.0, y: scale.physical_to_logical(scale.logical_to_physical(28.0)) };
            let content = LogicalPoint { x: 128.0, y: 40.0 };
            let on_window = PhysicalPoint {
                x: scale.logical_to_physical(content.x + origin.x),
                y: scale.logical_to_physical(content.y + origin.y),
            };
            assert_eq!(content_point(on_window, dpi, origin), content, "{dpi}: a round trip lands where it started");
            assert_eq!(client_point(content, dpi, origin), on_window, "{dpi}: and so does the way back");
            let top = content_point(PhysicalPoint { x: 0, y: 0 }, dpi, origin);
            assert_eq!(top.y, -origin.y, "{dpi}: the margin is above the content");
        }
        let none = LogicalPoint { x: 0.0, y: 0.0 };
        assert_eq!(content_point(PhysicalPoint { x: 30, y: 45 }, 144, none), LogicalPoint { x: 20.0, y: 30.0 }, "no origin: the plain scale");
    }
}
