//! The thumbnails of the Account layout row: a small Start panel with the
//! picture and name where the layout puts them, drawn in one ink so the
//! chosen layout takes the accent as a whole.

// -- Crate Imports --
use crate::config::AccountLayout;
use crate::render::{Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape};

/// The room a thumbnail takes.
pub(super) const THUMB_WIDTH: f32 = 64.0;
pub(super) const THUMB_HEIGHT: f32 = 44.0;

/// How much of the ink the panel's outline and the lines standing for text
/// keep.
const OUTLINE_OPACITY: f32 = 0.45;
const TEXT_OPACITY: f32 = 0.55;
const STROKE_WIDTH: f32 = 1.2;
/// The gap between two lines standing for text, and their length.
const TEXT_PITCH: f32 = 5.0;
const TEXT_LENGTH: f32 = 16.0;

/// A thumbnail's drawing, in the thumbnail's own coordinates from its corner.
struct Sketch<'context, 'frame> {
    context: &'context mut RenderContext<'frame>,
    corner: LogicalPoint,
    ink: Color,
}

impl Sketch<'_, '_> {
    fn point(&self, (x, y): (f32, f32)) -> LogicalPoint {
        LogicalPoint {
            x: self.corner.x + x,
            y: self.corner.y + y,
        }
    }

    fn outline(&mut self, (x, y, width, height): (f32, f32, f32, f32), radius: f32) -> Result<(), RenderError> {
        let bounds = LogicalRect {
            left: self.corner.x + x,
            top: self.corner.y + y,
            right: self.corner.x + x + width,
            bottom: self.corner.y + y + height,
        };
        self.context
            .outline_shape(&Shape::RoundedRect { bounds, radius }, self.ink.with_alpha(OUTLINE_OPACITY))
    }

    fn dot(&mut self, (x, y): (f32, f32), radius: f32) -> Result<(), RenderError> {
        let bounds = LogicalRect {
            left: self.corner.x + x - radius,
            top: self.corner.y + y - radius,
            right: self.corner.x + x + radius,
            bottom: self.corner.y + y + radius,
        };
        self.context
            .fill_shape(&Shape::RoundedRect { bounds, radius }, Fill::Solid(self.ink))
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), opacity: f32) -> Result<(), RenderError> {
        let (from, to) = (self.point(from), self.point(to));
        self.context.draw_line(from, to, STROKE_WIDTH, self.ink.with_alpha(opacity))
    }

    /// Lines standing for text, from `first` down to `last`.
    fn text_lines(&mut self, x: f32, (first, last): (f32, f32)) -> Result<(), RenderError> {
        let mut y = first;
        while y <= last {
            self.line((x, y), (x + TEXT_LENGTH, y), TEXT_OPACITY)?;
            y += TEXT_PITCH;
        }
        Ok(())
    }

    /// The panel and the search and tiles beside it.
    fn frame(&mut self) -> Result<(), RenderError> {
        self.outline((3.0, 3.0, 26.0, 38.0), 3.0)?;
        self.outline((33.0, 5.0, 26.0, 8.0), 2.0)?;
        self.outline((33.0, 17.0, 12.0, 12.0), 2.0)?;
        self.outline((47.0, 17.0, 12.0, 12.0), 2.0)
    }

    /// The account where `layout` puts it, with the panel's lines under it.
    fn account(&mut self, layout: AccountLayout) -> Result<(), RenderError> {
        match layout {
            AccountLayout::Compact => {
                self.dot((9.0, 10.0), 2.5)?;
                self.line((14.0, 10.0), (24.0, 10.0), 1.0)?;
                self.text_lines(8.0, (18.0, 34.0))
            }
            AccountLayout::Row => {
                self.dot((10.0, 11.0), 4.0)?;
                self.line((17.0, 9.0), (26.0, 9.0), 1.0)?;
                self.line((17.0, 13.0), (23.0, 13.0), 1.0)?;
                self.text_lines(8.0, (21.0, 34.0))
            }
            AccountLayout::TwoLines => {
                self.dot((10.0, 10.0), 3.5)?;
                self.line((16.0, 8.0), (25.0, 8.0), 1.0)?;
                self.line((16.0, 12.0), (22.0, 12.0), TEXT_OPACITY)?;
                self.text_lines(8.0, (19.0, 34.0))
            }
            AccountLayout::Stacked => {
                self.dot((16.0, 11.0), 5.0)?;
                self.line((10.0, 20.0), (22.0, 20.0), 1.0)?;
                self.text_lines(8.0, (26.0, 36.0))
            }
            AccountLayout::Notch => {
                self.dot((16.0, 3.0), 5.0)?;
                self.line((10.0, 14.0), (22.0, 14.0), 1.0)?;
                self.text_lines(8.0, (20.0, 36.0))
            }
            AccountLayout::InSearch => {
                self.text_lines(8.0, (8.0, 34.0))?;
                self.dot((38.0, 9.0), 2.0)
            }
            AccountLayout::Footer => {
                self.text_lines(8.0, (8.0, 28.0))?;
                self.dot((9.0, 35.0), 2.5)?;
                self.line((14.0, 35.0), (20.0, 35.0), 1.0)?;
                self.dot((23.0, 35.0), 1.5)?;
                self.dot((27.0, 35.0), 1.5)
            }
        }
    }
}

/// Draw `layout`'s thumbnail with its top-left at `corner`, in `ink`. What
/// hangs over the thumbnail's edge, the notch's picture, is cut at it.
pub(super) fn draw_thumb(
    context: &mut RenderContext<'_>,
    layout: AccountLayout,
    corner: LogicalPoint,
    ink: Color,
) -> Result<(), RenderError> {
    let clip = LogicalRect {
        left: corner.x,
        top: corner.y,
        right: corner.x + THUMB_WIDTH,
        bottom: corner.y + THUMB_HEIGHT,
    };
    context.with_clip(clip, |context| {
        let mut sketch = Sketch { context, corner, ink };
        sketch.frame()?;
        sketch.account(layout)
    })
}
