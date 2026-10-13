//! Where the quick settings panel's rows sit, in the panel's own DIPs, top
//! to bottom: the media row while a session exists, the radio tiles while
//! Windows lists a radio, the strip under them while it has something to
//! say, Quiet mode's and Focus's tiles, the volume row, the mixer's rows while it is open (four at most in
//! view, the rest scrolled), the output row, the network row, energy saver
//! (with a battery) and the power mode, the rows to Airplane mode, Do not
//! disturb and Night light, and the footer. Nothing here is sized by the
//! words or the values it shows, but the strip's lines.

// -- Crate Imports --
use crate::render::{LogicalPoint, LogicalRect};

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
/// A radio tile, and the gap between two.
pub(super) const TILE_WIDTH: f32 = 160.0;
const TILE_HEIGHT: f32 = 72.0;
const TILE_GAP: f32 = 8.0;
/// The split at a tile's end that opens Windows' own list.
pub(super) const TILE_SPLIT: f32 = 28.0;
/// The strip under the tiles: one line, and one more for each line its
/// words wrap to.
pub(super) const STRIP_LINE: f32 = 40.0;
pub(super) const STRIP_MORE: f32 = 16.0;
/// A row that opens one of Windows' pages, on one line.
const LINK_ROW: f32 = 32.0;
/// The rows to Airplane mode, Do not disturb and Night light.
pub(super) const LINKS: usize = 3;

/// Which of the panel's optional sections show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sections {
    pub(super) media: bool,
    /// How many radio tiles Windows lists.
    pub(super) tiles: usize,
    /// The strip's height, while it shows.
    pub(super) strip: Option<f32>,
    /// The machine has a battery: energy saver gets its row.
    pub(super) battery: bool,
}

/// The rows of one panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    pub(super) media: Option<LogicalRect>,
    pub(super) tiles: [Option<LogicalRect>; 2],
    pub(super) strip: Option<LogicalRect>,
    /// Quiet mode's tile and Focus's, always there.
    pub(super) calm: [LogicalRect; 2],
    pub(super) volume: LogicalRect,
    /// The mixer's viewport and how many rows it holds in view.
    pub(super) mixer: Option<(LogicalRect, usize)>,
    pub(super) output: LogicalRect,
    pub(super) network: LogicalRect,
    pub(super) energy_saver: Option<LogicalRect>,
    pub(super) power_mode: LogicalRect,
    pub(super) links: [LogicalRect; LINKS],
    pub(super) footer: LogicalRect,
    pub(super) height: f32,
    /// How much of the rows above the footer a short screen keeps out of
    /// view, scrolled through.
    pub(super) overflow: f32,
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
    /// The rows for a panel with `sections`, and a mixer of `mixer_rows`
    /// rows in view when it is open.
    pub(super) fn new(sections: Sections, mixer_rows: Option<usize>) -> Geometry {
        let mut top = TOP;
        let media = sections.media.then(|| {
            let row = rect(8.0, top + 4.0, WIDTH - 16.0, ROW);
            top += SLOT;
            row
        });
        let tile = |index: usize, top: f32| {
            let left = CONTENT_LEFT + index as f32 * (TILE_WIDTH + TILE_GAP);
            (index < sections.tiles).then(|| rect(left, top, TILE_WIDTH, TILE_HEIGHT))
        };
        let tiles = [tile(0, top + 4.0), tile(1, top + 4.0)];
        if sections.tiles > 0 {
            top += TILE_HEIGHT + SECTION_GAP;
        }
        let strip = sections.strip.map(|height| {
            let strip = rect(CONTENT_LEFT, top + 4.0, CONTENT_RIGHT - CONTENT_LEFT, height);
            top += height + SECTION_GAP;
            strip
        });
        let calm = std::array::from_fn(|index| {
            rect(CONTENT_LEFT + index as f32 * (TILE_WIDTH + TILE_GAP), top + 4.0, TILE_WIDTH, TILE_HEIGHT)
        });
        top += TILE_HEIGHT + SECTION_GAP;
        let volume = rect(0.0, top, WIDTH, ROW);
        top += ROW;
        let mixer = mixer_rows.map(|rows| {
            let rows = rows.min(MIXER_ROWS);
            let viewport = rect(0.0, top + SECTION_GAP, WIDTH, ROW * rows as f32);
            top += SECTION_GAP + viewport.height();
            (viewport, rows)
        });
        let output = rect(8.0, top + 4.0, WIDTH - 16.0, ROW);
        top += SLOT;
        let network = rect(8.0, top + 4.0, WIDTH - 16.0, ROW);
        top += SLOT;
        let energy_saver = sections.battery.then(|| {
            let row = rect(8.0, top, WIDTH - 16.0, ROW);
            top += ROW;
            row
        });
        let power_mode = rect(8.0, top, WIDTH - 16.0, ROW);
        top += ROW;
        let links = std::array::from_fn(|index| rect(8.0, top + index as f32 * LINK_ROW, WIDTH - 16.0, LINK_ROW));
        top += LINK_ROW * LINKS as f32 + SECTION_GAP * 2.0;
        let footer = rect(0.0, top, WIDTH, ROW);
        Geometry {
            media,
            tiles,
            strip,
            calm,
            volume,
            mixer,
            output,
            network,
            energy_saver,
            power_mode,
            links,
            footer,
            height: top + ROW,
            overflow: 0.0,
        }
    }

    /// Whether `point` lands on the rows above the footer, where they show.
    pub(super) fn in_body(&self, point: LogicalPoint) -> bool {
        point.y >= 0.0 && point.y < self.footer.top
    }

    /// The rows of a panel no taller than `most`: the footer pinned at its
    /// foot, and every row above it moved up by `scroll` (held inside what
    /// overflows), to show through the body above the footer.
    pub(super) fn within(self, most: f32, scroll: f32) -> Geometry {
        let overflow = (self.height - most.max(ROW * 2.0)).max(0.0);
        if overflow <= 0.0 {
            return self;
        }
        let up = scroll.clamp(0.0, overflow);
        let lift = |rect: LogicalRect| LogicalRect {
            top: rect.top - up,
            bottom: rect.bottom - up,
            ..rect
        };
        Geometry {
            media: self.media.map(lift),
            tiles: self.tiles.map(|tile| tile.map(lift)),
            strip: self.strip.map(lift),
            calm: self.calm.map(lift),
            volume: lift(self.volume),
            mixer: self.mixer.map(|(viewport, rows)| (lift(viewport), rows)),
            output: lift(self.output),
            network: lift(self.network),
            energy_saver: self.energy_saver.map(lift),
            power_mode: lift(self.power_mode),
            links: self.links.map(lift),
            footer: LogicalRect {
                top: self.footer.top - overflow,
                bottom: self.footer.bottom - overflow,
                ..self.footer
            },
            height: self.height - overflow,
            overflow,
        }
    }

    /// The mixer rows that fit a panel no taller than `most`, of `wanted`.
    pub(super) fn mixer_rows_within(sections: Sections, wanted: usize, most: f32) -> usize {
        (0..=wanted.min(MIXER_ROWS))
            .rev()
            .find(|rows| Geometry::new(sections, Some(*rows)).height <= most)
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

    /// A tile's split that opens Windows' own list, at its end.
    pub(super) fn tile_split(tile: LogicalRect) -> LogicalRect {
        LogicalRect {
            left: tile.right - TILE_SPLIT,
            ..tile
        }
    }

    /// The strip's button, at its end.
    pub(super) fn strip_button(strip: LogicalRect, width: f32) -> LogicalRect {
        let middle = (strip.top + strip.bottom) / 2.0;
        rect(strip.right - 12.0 - width, middle - 12.0, width, 24.0)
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
    use super::{Geometry, MIXER_ROWS, Sections, TILE_WIDTH};

    const EVERYTHING: Sections = Sections { media: true, tiles: 2, strip: Some(40.0), battery: true };

    #[test]
    fn the_rows_stack_in_order_and_the_height_follows_them() {
        let bare = Geometry::new(Sections::default(), None);
        assert!(bare.volume.bottom <= bare.output.top && bare.output.bottom <= bare.network.top);
        assert!(bare.network.bottom <= bare.power_mode.top && bare.power_mode.bottom <= bare.links[0].top);
        assert!(bare.links[2].bottom <= bare.footer.top);
        assert_eq!(bare.height, bare.footer.bottom);
        assert!(bare.energy_saver.is_none() && bare.strip.is_none() && bare.tiles == [None, None]);
        let full = Geometry::new(EVERYTHING, Some(9));
        let media = full.media.expect("a media row");
        let [Some(wifi), Some(bluetooth)] = full.tiles else {
            panic!("two tiles");
        };
        let strip = full.strip.expect("a strip");
        assert!(media.bottom <= wifi.top && wifi.bottom <= strip.top && strip.bottom <= full.volume.top);
        assert_eq!((wifi.width(), bluetooth.width()), (TILE_WIDTH, TILE_WIDTH));
        assert_eq!((wifi.left, bluetooth.right), (16.0, 344.0), "two tiles fill the content");
        let (viewport, rows) = full.mixer.expect("the mixer");
        assert_eq!(rows, MIXER_ROWS, "four rows in view at most");
        assert!(full.volume.bottom <= viewport.top && viewport.bottom <= full.output.top);
        let saver = full.energy_saver.expect("a battery gives energy saver its row");
        assert!(full.network.bottom <= saver.top && saver.bottom <= full.power_mode.top);
        assert!(full.height > bare.height);
        let one = Geometry::new(Sections { tiles: 1, ..Sections::default() }, None);
        let first = one.tiles[0].map(|tile| (tile.left, tile.width()));
        assert_eq!(first, Some((16.0, TILE_WIDTH)), "one tile keeps its width at the left");
        assert_eq!(one.tiles[1], None);
    }

    #[test]
    fn the_panel_without_media_or_mixer_is_as_tall_as_its_rows_say() {
        let laptop = Sections { media: false, tiles: 2, strip: None, battery: true };
        assert_eq!(Geometry::new(laptop, None).height, 584.0);
        let desktop = Sections { battery: false, ..laptop };
        assert_eq!(Geometry::new(desktop, None).height, 536.0, "no battery: no energy saver row");
    }

    #[test]
    fn quiet_mode_and_focus_tiles_sit_under_the_radios_and_over_the_volume_always() {
        let full = Geometry::new(Sections { tiles: 2, strip: Some(40.0), ..Sections::default() }, None);
        let [quiet, focus] = full.calm;
        let strip = full.strip.expect("the strip");
        assert!(strip.bottom <= quiet.top && quiet.bottom <= full.volume.top, "under the strip, over the volume");
        assert_eq!((quiet.left, quiet.width(), quiet.height()), (16.0, TILE_WIDTH, 72.0));
        assert_eq!((focus.left, focus.right, focus.top), (16.0 + TILE_WIDTH + 8.0, 344.0, quiet.top), "beside it");
        let bare = Geometry::new(Sections::default(), None);
        assert_eq!(bare.calm[0].top, 12.0, "with no radio they lead the panel");
        let tall = Geometry::new(Sections { tiles: 2, ..Sections::default() }, None);
        assert_eq!(tall.within(200.0, 40.0).calm[0].top, tall.calm[0].top - 40.0, "they scroll with the rows");
    }

    #[test]
    fn the_mixer_gives_rows_back_to_fit_a_short_screen() {
        let tall = Geometry::new(EVERYTHING, Some(4)).height;
        assert_eq!(Geometry::mixer_rows_within(EVERYTHING, 6, tall), 4);
        assert_eq!(Geometry::mixer_rows_within(EVERYTHING, 6, tall - 1.0), 3);
        assert_eq!(Geometry::mixer_rows_within(EVERYTHING, 2, 10_000.0), 2);
        assert_eq!(Geometry::mixer_rows_within(Sections::default(), 3, 0.0), 0);
    }

    #[test]
    fn a_short_screen_pins_the_footer_and_scrolls_the_rows_above_it() {
        let full = Geometry::new(EVERYTHING, Some(2));
        assert_eq!(full.within(full.height, 40.0), full, "a panel that fits never scrolls");
        let short = full.within(500.0, 0.0);
        assert_eq!((short.height, short.overflow), (500.0, full.height - 500.0));
        assert_eq!(short.footer.bottom, 500.0, "the footer stays at the foot");
        assert_eq!(short.volume, full.volume, "unscrolled, the rows stay");
        let scrolled = full.within(500.0, 60.0);
        assert_eq!(scrolled.volume.top, full.volume.top - 60.0);
        assert_eq!(scrolled.links[2].top, full.links[2].top - 60.0);
        let far = full.within(500.0, 10_000.0);
        assert_eq!(far.links[2].bottom, full.links[2].bottom - far.overflow, "never past the last row");
        assert!(far.links[2].bottom <= far.footer.top + 16.0 + 1e-3);
    }
}
