//! Where the quick settings panel's rows sit, in the panel's own DIPs, top
//! to bottom: the media row while a session exists, the volume row, the
//! mixer's rows while it is open (four at most in view, the rest scrolled),
//! the output row, and the footer. Nothing here is sized by the words or the
//! values it shows.

// -- Crate Imports --
use crate::render::LogicalRect;

/// The panel's width, and its content's start and end.
pub(super) const WIDTH: f32 = 360.0;
const CONTENT_LEFT: f32 = 16.0;
const CONTENT_RIGHT: f32 = 344.0;
/// The space above the first row.
const TOP: f32 = 8.0;
/// A row, and the slot a list row sits in.
pub(super) const ROW: f32 = 48.0;
const SLOT: f32 = 56.0;
/// The gap between sections.
const SECTION_GAP: f32 = 8.0;
/// The mixer's rows in view at most.
pub(super) const MIXER_ROWS: usize = 4;

/// The rows of one panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    pub(super) media: Option<LogicalRect>,
    pub(super) volume: LogicalRect,
    /// The mixer's viewport and how many rows it holds in view.
    pub(super) mixer: Option<(LogicalRect, usize)>,
    pub(super) output: LogicalRect,
    pub(super) footer: LogicalRect,
    pub(super) height: f32,
}

/// A rect from its left, top and size.
fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

impl Geometry {
    /// The rows for a panel with a media row or not, and a mixer of
    /// `mixer_rows` rows in view when it is open.
    pub(super) fn new(media: bool, mixer_rows: Option<usize>) -> Geometry {
        let mut top = TOP;
        let media = media.then(|| {
            let row = rect(8.0, top + 4.0, WIDTH - 16.0, ROW);
            top += SLOT;
            row
        });
        let volume = rect(0.0, top, WIDTH, ROW);
        top += ROW;
        let mixer = mixer_rows.map(|rows| {
            let rows = rows.min(MIXER_ROWS);
            let viewport = rect(0.0, top + SECTION_GAP, WIDTH, ROW * rows as f32);
            top += SECTION_GAP + viewport.height();
            (viewport, rows)
        });
        let output = rect(8.0, top + 4.0, WIDTH - 16.0, ROW);
        top += SLOT + SECTION_GAP;
        let footer = rect(0.0, top, WIDTH, ROW);
        Geometry {
            media,
            volume,
            mixer,
            output,
            footer,
            height: top + ROW,
        }
    }

    /// The mixer rows that fit a panel no taller than `most`, of `wanted`.
    pub(super) fn mixer_rows_within(media: bool, wanted: usize, most: f32) -> usize {
        (0..=wanted.min(MIXER_ROWS))
            .rev()
            .find(|rows| Geometry::new(media, Some(*rows)).height <= most)
            .unwrap_or(0)
    }

    /// The media row's play and pause button.
    pub(super) fn media_play(&self) -> Option<LogicalRect> {
        self.media.map(|row| rect(312.0, row.top + 8.0, 32.0, 32.0))
    }

    /// The media row's art box.
    pub(super) fn media_art(&self) -> Option<LogicalRect> {
        self.media.map(|row| rect(CONTENT_LEFT, row.top + 8.0, 32.0, 32.0))
    }

    pub(super) fn mute(&self) -> LogicalRect {
        rect(CONTENT_LEFT, self.volume.top + 4.0, 40.0, 40.0)
    }

    /// The volume slider's band: 24 tall, centred on the row.
    pub(super) fn volume_slider(&self) -> LogicalRect {
        rect(64.0, self.volume.top + 12.0, 200.0, 24.0)
    }

    /// The level's number, right-aligned.
    pub(super) fn level(&self) -> LogicalRect {
        rect(272.0, self.volume.top, 36.0, ROW)
    }

    pub(super) fn mixer_chevron(&self) -> LogicalRect {
        rect(312.0, self.volume.top + 8.0, 32.0, 32.0)
    }

    /// The mixer's row `index`, scrolled up by `scroll`.
    pub(super) fn mixer_row(&self, index: usize, scroll: f32) -> Option<LogicalRect> {
        let (viewport, _) = self.mixer?;
        Some(rect(0.0, viewport.top + ROW * index as f32 - scroll, WIDTH, ROW))
    }

    /// A mixer row's mute button, slider band and level.
    pub(super) fn session_parts(row: LogicalRect) -> (LogicalRect, LogicalRect, LogicalRect) {
        (
            rect(CONTENT_LEFT, row.top + 8.0, 32.0, 32.0),
            rect(56.0, row.top + 22.0, 240.0, 16.0),
            rect(300.0, row.top + 20.0, CONTENT_RIGHT - 300.0, 20.0),
        )
    }

    pub(super) fn gear(&self) -> LogicalRect {
        rect(312.0, self.footer.top + 8.0, 32.0, 32.0)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Geometry, MIXER_ROWS};

    #[test]
    fn the_rows_stack_in_order_and_the_height_follows_them() {
        let bare = Geometry::new(false, None);
        assert!(bare.volume.bottom <= bare.output.top && bare.output.bottom <= bare.footer.top);
        assert_eq!(bare.height, bare.footer.bottom);
        let full = Geometry::new(true, Some(9));
        let media = full.media.expect("a media row");
        assert!(media.bottom <= full.volume.top);
        let (viewport, rows) = full.mixer.expect("the mixer");
        assert_eq!(rows, MIXER_ROWS, "four rows in view at most");
        assert!(full.volume.bottom <= viewport.top && viewport.bottom <= full.output.top);
        assert!(full.height > bare.height);
    }

    #[test]
    fn the_mixer_gives_rows_back_to_fit_a_short_screen() {
        let tall = Geometry::new(true, Some(4)).height;
        assert_eq!(Geometry::mixer_rows_within(true, 6, tall), 4);
        assert_eq!(Geometry::mixer_rows_within(true, 6, tall - 1.0), 3);
        assert_eq!(Geometry::mixer_rows_within(true, 2, 10_000.0), 2);
        assert_eq!(Geometry::mixer_rows_within(false, 3, 0.0), 0);
    }
}
