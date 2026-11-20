//! The scroll thumbs of a view that overflows its canvas: a bar along the
//! right edge and one along the bottom, each as long as the share of the
//! content that shows.

// -- Crate Imports --
use super::{SAME, ZoomView};
use crate::render::LogicalRect;

/// A thumb's width, its room from the canvas's edge and the least it gets
/// along it.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 4.0;
const THUMB_LEAST: f32 = 24.0;

/// The scroll thumbs of a still that overflows the canvas, along its right
/// edge and its bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thumbs {
    pub vertical: Option<LogicalRect>,
    pub horizontal: Option<LogicalRect>,
}

impl ZoomView {
    /// The scroll thumbs of the part of the still that shows, only along an
    /// axis it overflows.
    pub fn thumbs(&self) -> Thumbs {
        let (k, centre) = (self.per_pixel(), self.centre());
        let along = |size: u32, canvas: (f32, f32), at: f32| -> Option<(f32, f32)> {
            let (content, view) = (size as f32 * k, canvas.1 - canvas.0);
            if content <= view + SAME {
                return None;
            }
            let track = view - THUMB_INSET * 2.0;
            let length = (track * view / content).max(THUMB_LEAST).min(track);
            let scrolled = (at * k - view / 2.0) / (content - view);
            Some((canvas.0 + THUMB_INSET + (track - length) * scrolled.clamp(0.0, 1.0), length))
        };
        let (canvas, right, bottom) = (self.canvas, self.canvas.right - THUMB_INSET, self.canvas.bottom - THUMB_INSET);
        let (across, down) = (centre.0 - self.skip.0 as f32, centre.1 - self.skip.1 as f32);
        Thumbs {
            vertical: along(self.still.1, (canvas.top, canvas.bottom), down)
                .map(|(top, length)| LogicalRect { left: right - THUMB_WIDTH, top, right, bottom: top + length }),
            horizontal: along(self.still.0, (canvas.left, canvas.right), across)
                .map(|(left, length)| LogicalRect { left, top: bottom - THUMB_WIDTH, right: left + length, bottom }),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::ZoomView;
    use crate::render::LogicalRect;

    #[test]
    fn a_part_of_the_still_gets_the_thumbs_of_a_still_of_its_own_size() {
        let canvas = LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 };
        let mut part = ZoomView::new((4000, 3000), 96);
        part.set_canvas(canvas);
        part.show((1000, 500), (2000, 1000), true);
        part.zoom_to(1.0, None);
        let mut alone = ZoomView::new((2000, 1000), 96);
        alone.set_canvas(canvas);
        alone.zoom_to(1.0, None);
        assert!(part.thumbs().vertical.is_some() && part.thumbs().horizontal.is_some());
        assert_eq!(part.thumbs(), alone.thumbs(), "the corner the part starts at does not move the thumbs");
        assert_eq!(part.still_rect().width(), 2000.0);
    }
}
