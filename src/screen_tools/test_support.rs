//! Synthetic frames for the screen tools' tests: solid screens and rectangles
//! painted on them, at any origin and DPI, so no test touches a real screen.

// -- Crate Imports --
use super::session::frame_set::{Frame, Pixel, VirtualPoint, VirtualRect};

pub(super) const GREY: Pixel = Pixel { red: 40, green: 40, blue: 40 };
pub(super) const TEAL: Pixel = Pixel { red: 0, green: 128, blue: 128 };
pub(super) const ORANGE: Pixel = Pixel { red: 240, green: 120, blue: 20 };

pub(super) fn point(x: i32, y: i32) -> VirtualPoint {
    VirtualPoint { x, y }
}

/// A frame filled with one colour, as BGRA bytes.
pub(super) fn solid(origin: (i32, i32), size: (u32, u32), dpi: u32, colour: Pixel) -> Frame<Vec<u8>> {
    painted(origin, size, dpi, colour, &[])
}

/// A frame filled with `background`, then each rectangle (desktop pixels,
/// right and bottom exclusive) painted over it in order.
pub(super) fn painted(
    origin: (i32, i32),
    size: (u32, u32),
    dpi: u32,
    background: Pixel,
    shapes: &[(VirtualRect, Pixel)],
) -> Frame<Vec<u8>> {
    let mut bytes = Vec::with_capacity(size.0 as usize * size.1 as usize * 4);
    for row in 0..size.1 as i32 {
        for column in 0..size.0 as i32 {
            let here = point(origin.0 + column, origin.1 + row);
            let colour = shapes
                .iter()
                .rev()
                .find(|(area, _)| area.contains(here))
                .map_or(background, |(_, colour)| *colour);
            bytes.extend_from_slice(&[colour.blue, colour.green, colour.red, 255]);
        }
    }
    Frame::new(point(origin.0, origin.1), size.0, size.1, dpi, bytes).expect("a whole frame")
}
