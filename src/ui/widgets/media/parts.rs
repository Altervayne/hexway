//! Where the media controls' parts sit inside their element: the title area
//! (the art, then the words), then previous, play and pause, and next, at
//! each fit and placement. The parts answer the pointer apart: the title area
//! opens the panel, each button acts on the bar. On a horizontal bar the
//! 4 DIP gap after the title area is split at its middle, so the pointer is
//! always on one part or another; on a vertical bar the slim square is all
//! title area and a Wide card or row lays its buttons out under or beside
//! the words.

// -- Crate Imports --
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::bar::{BarSpec, MediaFit, Orientation, media_button, title_area};

/// A part of the media controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaPart {
    /// The art and the words: opens the media panel.
    Title,
    Previous,
    PlayPause,
    Next,
}

/// The parts' rects, in bar DIPs, and the art's box inside the title area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct ChipParts {
    pub(in crate::ui) title: LogicalRect,
    pub(in crate::ui) art: LogicalRect,
    pub(in crate::ui) previous: Option<LogicalRect>,
    pub(in crate::ui) play: Option<LogicalRect>,
    pub(in crate::ui) next: Option<LogicalRect>,
}

/// The gap between the title area and the buttons.
const AREA_GAP: f32 = 4.0;

/// A square of `side` centred on `(x, y)`.
fn square(x: f32, y: f32, side: f32) -> LogicalRect {
    LogicalRect {
        left: x - side / 2.0,
        top: y - side / 2.0,
        right: x + side / 2.0,
        bottom: y + side / 2.0,
    }
}

/// The parts of media controls drawn at `fit` in `bounds`.
pub(in crate::ui) fn chip_parts(spec: &BarSpec, bounds: LogicalRect, fit: MediaFit) -> ChipParts {
    let middle = (bounds.top + bounds.bottom) / 2.0;
    if spec.orientation() == Orientation::Vertical {
        return vertical_parts(spec, bounds, fit);
    }
    let element = bounds.height();
    let button = media_button(element);
    // The art on a Thin island steps down to clear the island's end: a round
    // corner on premium, a point on console.
    let art_side = if element >= 32.0 {
        28.0
    } else if element >= 28.0 {
        24.0
    } else {
        20.0
    };
    let area = match fit {
        MediaFit::Full => title_area(spec),
        MediaFit::Untitled | MediaFit::Minimal => element,
    };
    let title = LogicalRect {
        right: bounds.left + area,
        ..bounds
    };
    let inset = (element - art_side) / 2.0;
    let art = square(bounds.left + inset + art_side / 2.0, middle, art_side);
    let first = title.right + AREA_GAP + button / 2.0;
    let at = |index: f32| Some(square(first + button * index, middle, button));
    let (previous, play, next) = match fit {
        MediaFit::Minimal => (None, at(0.0), None),
        MediaFit::Full | MediaFit::Untitled => (at(0.0), at(1.0), at(2.0)),
    };
    ChipParts {
        title,
        art,
        previous,
        play,
        next,
    }
}

/// The slim square, or a Wide card or row.
fn vertical_parts(spec: &BarSpec, bounds: LogicalRect, fit: MediaFit) -> ChipParts {
    let (left, top) = (bounds.left, bounds.top);
    if !spec.is_wide() {
        let centre_x = (bounds.left + bounds.right) / 2.0;
        let centre_y = (bounds.top + bounds.bottom) / 2.0;
        return ChipParts {
            title: bounds,
            art: square(centre_x, centre_y, 32.0),
            previous: None,
            play: None,
            next: None,
        };
    }
    if fit == MediaFit::Full {
        let row = |x: f32| Some(square(left + x + 14.0, top + 78.0, 28.0));
        return ChipParts {
            title: LogicalRect {
                bottom: top + 60.0,
                ..bounds
            },
            art: LogicalRect {
                left: left + 8.0,
                top: top + 8.0,
                right: left + 56.0,
                bottom: top + 56.0,
            },
            previous: row(62.0),
            play: row(98.0),
            next: row(134.0),
        };
    }
    ChipParts {
        title: LogicalRect {
            right: left + 184.0,
            ..bounds
        },
        art: square(left + 20.0, top + 20.0, 24.0),
        previous: None,
        play: Some(square(left + 202.0, top + 20.0, 28.0)),
        next: None,
    }
}

impl ChipParts {
    /// The part under `point`, from what the player allows: a button it
    /// reports unavailable answers nothing.
    pub(in crate::ui) fn part_at(&self, point: LogicalPoint, enabled: impl Fn(MediaPart) -> bool) -> Option<MediaPart> {
        let buttons = [
            (MediaPart::Previous, self.previous),
            (MediaPart::PlayPause, self.play),
            (MediaPart::Next, self.next),
        ];
        let reach = |rect: LogicalRect| LogicalRect {
            left: rect.left - AREA_GAP / 2.0,
            right: rect.right,
            top: rect.top.min(self.title.top),
            bottom: rect.bottom.max(self.title.bottom),
        };
        for (part, rect) in buttons {
            if rect.is_some_and(|rect| reach(rect).contains(point)) {
                return enabled(part).then_some(part);
            }
        }
        let title = LogicalRect {
            right: self.title.right + AREA_GAP / 2.0,
            ..self.title
        };
        title.contains(point).then_some(MediaPart::Title)
    }

    /// The rect of `part`, if it shows.
    pub(in crate::ui) fn rect_of(&self, part: MediaPart) -> Option<LogicalRect> {
        match part {
            MediaPart::Title => Some(self.title),
            MediaPart::Previous => self.previous,
            MediaPart::PlayPause => self.play,
            MediaPart::Next => self.next,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MediaPart, chip_parts};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::bar::layout_tests::spec;
    use crate::ui::bar::MediaFit;

    fn bounds(width: f32, height: f32) -> LogicalRect {
        LogicalRect {
            left: 100.0,
            top: 4.0,
            right: 100.0 + width,
            bottom: 4.0 + height,
        }
    }

    #[test]
    fn the_parts_follow_each_other_and_the_gap_splits_at_its_middle() {
        let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let parts = chip_parts(&look, bounds(300.0, 40.0), MediaFit::Full);
        assert_eq!(parts.title.right, 312.0);
        assert_eq!(parts.play.map(|play| (play.left, play.right)), Some((344.0, 372.0)));
        assert_eq!(parts.next.map(|next| next.right), Some(400.0), "the buttons fill the element");
        let at = |x: f32| parts.part_at(LogicalPoint { x, y: 20.0 }, |_| true);
        assert_eq!(at(150.0), Some(MediaPart::Title));
        assert_eq!(at(313.9), Some(MediaPart::Title));
        assert_eq!(at(314.1), Some(MediaPart::Previous));
        assert_eq!(at(350.0), Some(MediaPart::PlayPause));
        assert_eq!(at(390.0), Some(MediaPart::Next));
        let no_next = parts.part_at(LogicalPoint { x: 390.0, y: 20.0 }, |part| part != MediaPart::Next);
        assert_eq!(no_next, None, "an unavailable button answers nothing");
        let minimal = chip_parts(&look, bounds(72.0, 40.0), MediaFit::Minimal);
        assert!(minimal.previous.is_none() && minimal.next.is_none());
        assert_eq!(minimal.play.map(|play| play.right), Some(172.0));
    }

    #[test]
    fn a_slim_bar_shows_the_art_square_alone_and_a_wide_card_its_row_of_buttons() {
        let slim = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let square = chip_parts(&slim, bounds(40.0, 40.0), MediaFit::Full);
        assert!(square.play.is_none());
        assert_eq!(square.art.width(), 32.0);
        let wide = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
        let card = chip_parts(&wide, bounds(224.0, 104.0), MediaFit::Full);
        assert_eq!(card.previous.map(|previous| previous.left), Some(162.0));
        assert_eq!(card.next.map(|next| next.right), Some(262.0));
        let row = chip_parts(&wide, bounds(224.0, 40.0), MediaFit::Untitled);
        assert_eq!(row.play.map(|play| play.left), Some(288.0));
    }
}
