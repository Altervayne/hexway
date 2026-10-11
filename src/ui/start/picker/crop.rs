//! The crop stage: the whole picture letterboxed in 376 x 188, the part the
//! tile's size shows framed, and the other sizes as outlines around the same
//! focal point, so a resize keeps the subject. A drag moves the focal point,
//! the wheel and the slider zoom from 100 to 400 percent, and the arrows
//! nudge by one percent (ten with Shift). The frame is the same cover the
//! picture is decoded with, so what the stage frames is what the tile shows.
//! Settings frames the Start button's picture with the same pieces.

// -- Crate Imports --
use crate::config::{TileAppearance, TileSize};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::tile_face::fill_box;

/// The stage's size.
pub(in crate::ui) const STAGE_WIDTH: f32 = 376.0;
pub(in crate::ui) const STAGE_HEIGHT: f32 = 188.0;

/// A drag under way: on the stage, from where and from which focal point; or
/// on the zoom slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum CropDrag {
    Focus {
        from: LogicalPoint,
        focus: (u16, u16),
    },
    Zoom,
}

/// Where a picture of `picture` pixels sits letterboxed in `stage`.
pub(in crate::ui) fn letterbox(picture: (u32, u32), stage: LogicalRect) -> LogicalRect {
    let (width, height) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
    let scale = (stage.width() / width).min(stage.height() / height);
    let (shown_width, shown_height) = (width * scale, height * scale);
    let left = stage.left + ((stage.width() - shown_width) / 2.0).round();
    let top = stage.top + ((stage.height() - shown_height) / 2.0).round();
    LogicalRect {
        left,
        top,
        right: left + shown_width.round(),
        bottom: top + shown_height.round(),
    }
}

/// The part of the letterboxed picture `fit` a box of `size` shows, covered
/// around `look`'s focal point at its zoom.
pub(super) fn frame(fit: LogicalRect, size: TileSize, look: &TileAppearance) -> LogicalRect {
    box_frame(fit, fill_box(size), look.focus, look.zoom)
}

/// The part of the letterboxed picture `fit` a box of `box_size` DIPs shows,
/// covered around `focus` at `zoom`, both in percent.
pub(in crate::ui) fn box_frame(
    fit: LogicalRect,
    (box_width, box_height): (f32, f32),
    focus: (u16, u16),
    zoom: u16,
) -> LogicalRect {
    let (width, height) = (fit.width().max(1.0), fit.height().max(1.0));
    let zoom = f32::from(zoom.max(100)) / 100.0;
    let scale = (box_width / width).max(box_height / height) * zoom;
    let shown_width = (box_width / scale).min(width);
    let shown_height = (box_height / scale).min(height);
    let focus_x = f32::from(focus.0) / 100.0 * width;
    let focus_y = f32::from(focus.1) / 100.0 * height;
    let left = (focus_x - shown_width / 2.0).clamp(0.0, width - shown_width);
    let top = (focus_y - shown_height / 2.0).clamp(0.0, height - shown_height);
    LogicalRect {
        left: fit.left + left,
        top: fit.top + top,
        right: fit.left + left + shown_width,
        bottom: fit.top + top + shown_height,
    }
}

/// The focal point after a drag from `from` to `to` over the letterboxed
/// picture `fit`, starting at `focus`.
pub(in crate::ui) fn dragged_focus(
    fit: LogicalRect,
    from: LogicalPoint,
    to: LogicalPoint,
    focus: (u16, u16),
) -> (u16, u16) {
    let moved = |start: u16, delta: f32, span: f32| {
        (f32::from(start) + delta / span.max(1.0) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u16
    };
    (
        moved(focus.0, to.x - from.x, fit.width()),
        moved(focus.1, to.y - from.y, fit.height()),
    )
}

/// The zoom a press at `x` on the slider `track` sets, in percent.
pub(in crate::ui) fn zoom_at(track: LogicalRect, x: f32) -> u16 {
    let fraction = ((x - track.left) / track.width().max(1.0)).clamp(0.0, 1.0);
    (100.0 + fraction * 300.0).round() as u16
}

/// The focal point nudged by `step` percent across (`across`) or down.
pub(super) fn nudged(focus: (u16, u16), across: i32, down: i32) -> (u16, u16) {
    let step = |value: u16, by: i32| (i32::from(value) + by).clamp(0, 100) as u16;
    (step(focus.0, across), step(focus.1, down))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dragged_focus, frame, letterbox, zoom_at};
    use crate::config::{TileAppearance, TileSize};
    use crate::render::{LogicalPoint, LogicalRect};

    const STAGE: LogicalRect = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 376.0,
        bottom: 188.0,
    };

    #[test]
    fn a_picture_is_letterboxed_and_the_frame_keeps_the_box_shape() {
        let fit = letterbox((400, 400), STAGE);
        assert_eq!((fit.left, fit.width(), fit.height()), (94.0, 188.0, 188.0));
        let look = TileAppearance::default();
        let wide = frame(fit, TileSize::Wide, &look);
        assert!((wide.width() / wide.height() - 72.0 / 88.0).abs() < 0.01);
        let large = frame(fit, TileSize::Large, &look);
        assert_eq!((large.width(), large.height()), (188.0, 188.0));
        let zoomed = frame(
            fit,
            TileSize::Large,
            &TileAppearance {
                zoom: 200,
                ..TileAppearance::default()
            },
        );
        assert_eq!(zoomed.width(), 94.0);
    }

    #[test]
    fn a_drag_moves_the_focal_point_and_stays_inside() {
        let fit = letterbox((400, 200), STAGE);
        let from = LogicalPoint { x: 100.0, y: 50.0 };
        let to = LogicalPoint { x: 137.6, y: 50.0 };
        assert_eq!(dragged_focus(fit, from, to, (50, 50)), (60, 50));
        let far = LogicalPoint {
            x: 900.0,
            y: -900.0,
        };
        assert_eq!(dragged_focus(fit, from, far, (50, 50)), (100, 0));
        let track = LogicalRect {
            left: 100.0,
            top: 0.0,
            right: 400.0,
            bottom: 10.0,
        };
        assert_eq!(zoom_at(track, 100.0), 100);
        assert_eq!(zoom_at(track, 400.0), 400);
        assert_eq!(zoom_at(track, 250.0), 250);
    }
}
