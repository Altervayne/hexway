//! Where a ring is drawn: where it was asked for, moved just far enough inwards
//! to stay whole on its screen. Screen coordinates are physical pixels.

// -- Crate Imports --
use super::geometry::{Point, Rect};

// The gap kept between a ring and its screen's edge, in DIPs.
const MARGIN: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screen {
    /// The whole monitor: a ring may cover a bar.
    pub(crate) bounds: Rect,
    /// Physical pixels per DIP.
    pub(crate) scale: f64,
}

/// The centre of a ring reaching `extent` ring units, `size` times the medium
/// ring, asked for at `asked`. It falls on a whole pixel, so the pointer can be
/// moved exactly onto it.
pub(crate) fn place(extent: Rect, asked: Point, screen: Screen, size: f64) -> Point {
    let units = screen.scale * size;
    let margin = MARGIN * screen.scale;
    let bounds = screen.bounds;
    // `max` then `min`, not `clamp`: a screen smaller than the ring inverts the
    // limits.
    Point::new(
        asked
            .x
            .round()
            .max((bounds.left + margin - extent.left * units).ceil())
            .min((bounds.right - margin - extent.right * units).floor()),
        asked
            .y
            .round()
            .max((bounds.top + margin - extent.top * units).ceil())
            .min((bounds.bottom - margin - extent.bottom * units).floor()),
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::geometry::{Layout, Shape};
    use super::*;

    #[test]
    fn a_ring_moves_just_inside_every_edge_and_corner() {
        let extent = Layout::new(Shape::Comb, 8, 0.0).extent();
        for (left, top) in [(0.0, 0.0), (-2560.0, -300.0), (1920.0, -1440.0)] {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                for size in [0.85, 1.0, 1.2] {
                    let bounds = Rect { left, top, right: left + 2560.0, bottom: top + 1440.0 };
                    let screen = Screen { bounds, scale };
                    let middle = (left + 1280.0, top + 720.0);
                    for x in [bounds.left, middle.0, bounds.right - 1.0] {
                        for y in [bounds.top, middle.1, bounds.bottom - 1.0] {
                            let centre = place(extent, Point::new(x, y), screen, size);
                            let gaps = [
                                centre.x + extent.left * scale * size - bounds.left,
                                centre.y + extent.top * scale * size - bounds.top,
                                bounds.right - (centre.x + extent.right * scale * size),
                                bounds.bottom - (centre.y + extent.bottom * scale * size),
                            ];
                            let margin = 8.0 * scale;
                            assert!(gaps.iter().all(|gap| *gap >= margin - 1e-6), "{x} {y} {scale}: {gaps:?}");
                            // A moved axis stops within a pixel of the margin.
                            assert!(centre.x == x || gaps[0].min(gaps[2]) < margin + 1.0);
                            assert!(centre.y == y || gaps[1].min(gaps[3]) < margin + 1.0);
                            assert_eq!(centre, Point::new(centre.x.round(), centre.y.round()));
                        }
                    }
                    let free = Point::new(middle.0, middle.1);
                    assert_eq!(place(extent, free, screen, size), free);
                }
            }
        }
    }

    #[test]
    fn a_screen_smaller_than_the_ring_still_places_it() {
        let extent = Layout::new(Shape::Comb, 8, 0.0).extent();
        let screen = Screen { bounds: Rect { left: 0.0, top: 0.0, right: 100.0, bottom: 100.0 }, scale: 1.0 };
        let centre = place(extent, Point::new(50.0, 50.0), screen, 1.0);
        assert!(centre.x < 0.0 && centre.y < 0.0);
    }
}
