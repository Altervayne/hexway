//! Where a preview's cards sit and where each live thumbnail goes, apart from
//! drawing. Cards stand in a row beside a horizontal bar and in a column
//! beside a vertical one, 156 tall and 8 apart, with "New window" under
//! them; while a card in the panel shows its app's progress or its overlay's
//! words, every card's title row grows from 32 to 44 for the words under the
//! title, and while one has toolbar buttons every card gains a 32 row under
//! its title for them. A card takes its window's shape: its well keeps a
//! height of 116 and is as wide as the thumbnail at that height, the card
//! between 168 and 224 wide: a 16:9 window takes a card of 219 and fills it,
//! and only a window wider than 224 allows or narrower than 4:3 shows bands,
//! on one axis.
//! A thumbnail sits in its card's well, inset 2 so it clears the well's
//! rounded corners, its source's shape kept and never larger than the source
//! itself, on whole device pixels so DWM's edges and ours agree.

// -- Crate Imports --
use super::flyout::CLOSE_SIDE;
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::bar::LABEL_NARROWEST;

/// A card's size at its widest, and the gap between cards.
pub(super) const CARD: LogicalSize = LogicalSize {
    width: 224.0,
    height: 156.0,
};
const GAP: f32 = 8.0;
/// Where a card's title starts, after its icon.
const TITLE_START: f32 = 32.0;
/// The narrowest card: its title row keeps the bar's narrowest labelled
/// button for the title between the icon and a marked card's close button.
const NARROWEST_CARD: f32 = TITLE_START + LABEL_NARROWEST + CLOSE_SIDE + 2.0 * PADDING;
/// What a title row grows by for the progress words, a title row's own
/// height, and the toolbar's row.
const GROWN: f32 = 12.0;
const TITLE_ROW: f32 = 32.0;
const TOOLBAR_ROW: f32 = 32.0;
/// The panel's padding, and a row's: the well sits 8 in from the card.
const PADDING: f32 = 8.0;
/// The well's top and bottom within its card; it runs `PADDING` in from
/// either side. Its room, 112 tall, holds a 16:9 window within the widest
/// card's 204.
const WELL_TOP: f32 = 8.0;
const WELL_BOTTOM: f32 = 124.0;
/// How far a thumbnail stays inside its well.
const WELL_INSET: f32 = 2.0;
/// The "New window" row under the cards, and the gap before it.
pub(super) const NEW_WINDOW_ROW: f32 = 32.0;
/// The most windows shown as cards; more show as a list.
pub const MOST_CARDS: usize = 5;

/// A previewed window as its thumbnail shows it: its size in DIPs, and
/// whether it is DWM's image of it from when it minimized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewSource {
    pub size: LogicalSize,
    pub minimized: bool,
}

/// How the cards stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardLayout {
    /// Side by side, beside a horizontal bar.
    Row,
    /// Stacked, beside a left bar, and beside a right one: the cards meet
    /// the panel's side toward the bar, so a narrower card's gap faces away.
    Column,
    RightColumn,
}

/// The rows every card of a panel adds under its well: the words under the
/// title, and the toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct CardRows {
    pub(super) words: bool,
    pub(super) toolbar: bool,
}

impl CardRows {
    /// Both sets of rows together: a row once grown stays.
    pub(super) fn with(self, other: CardRows) -> CardRows {
        CardRows { words: self.words || other.words, toolbar: self.toolbar || other.toolbar }
    }
}

/// A card's height with `rows`.
fn card_height(rows: CardRows) -> f32 {
    CARD.height + if rows.words { GROWN } else { 0.0 } + if rows.toolbar { TOOLBAR_ROW } else { 0.0 }
}

/// A card's width for a window whose thumbnail shows it `source` DIPs large,
/// at `scale`: as wide as the thumbnail at the well's full height, never
/// narrower than `least` nor wider than `CARD`, on whole device pixels so a
/// card at a whole pixel puts its thumbnail's room on whole pixels too. A
/// source of no known size takes the widest card.
pub(super) fn card_width(source: Option<LogicalSize>, least: f32, scale: DpiScale) -> f32 {
    let pixel = scale.device_pixel();
    let widest = whole_pixels(CARD.width, pixel, false);
    let least = whole_pixels(least, pixel, true).min(widest);
    let known = |length: f32| length.is_finite() && length >= 1.0;
    let Some(source) = source.filter(|source| known(source.width) && known(source.height)) else {
        return scale.physical_to_logical(widest);
    };
    // The room's edges as `fit` takes them, for a card on whole device
    // pixels.
    let inset = whole_pixels(PADDING + WELL_INSET, pixel, true);
    let room_height = whole_pixels(WELL_BOTTOM - WELL_INSET, pixel, false) - whole_pixels(WELL_TOP + WELL_INSET, pixel, true);
    let (source_width, source_height) = (source.width / pixel, source.height / pixel);
    let shown = (source_width * (room_height as f32 / source_height).min(1.0)).floor().max(1.0) as i32;
    scale.physical_to_logical((shown + 2 * inset).clamp(least, widest))
}

/// `logical` in whole device pixels of `pixel` DIPs, rounded `up` or down;
/// a length a rounding error away from a whole pixel is that pixel.
fn whole_pixels(logical: f32, pixel: f32, up: bool) -> i32 {
    let pixels = logical / pixel;
    let whole = if up { (pixels - 0.001).ceil() } else { (pixels + 0.001).floor() };
    whole as i32
}

/// The width of a card at `index` of `widths`; a card past them is the
/// widest.
fn width_at(widths: &[f32], index: usize) -> f32 {
    widths.get(index).copied().unwrap_or(CARD.width)
}

/// The panel's size for cards of `widths`, and a "New window" row when
/// `new_window`; without the row its room is not there.
pub(super) fn cards_panel(widths: &[f32], layout: CardLayout, grown: CardRows, new_window: bool) -> LogicalSize {
    let count = widths.len().max(1);
    let height = card_height(grown);
    let row = if new_window { GAP + NEW_WINDOW_ROW } else { 0.0 };
    match layout {
        CardLayout::Row => LogicalSize {
            width: PADDING * 2.0 + (0..count).map(|index| width_at(widths, index)).sum::<f32>() + (count - 1) as f32 * GAP,
            height: PADDING + height + row + PADDING,
        },
        CardLayout::Column | CardLayout::RightColumn => LogicalSize {
            width: widest(widths) + PADDING * 2.0,
            height: PADDING * 2.0 + count as f32 * height + (count - 1) as f32 * GAP + row,
        },
    }
}

/// The widest of cards of `widths`.
fn widest(widths: &[f32]) -> f32 {
    (0..widths.len().max(1)).map(|index| width_at(widths, index)).fold(0.0, f32::max)
}

/// The card at `index` of cards of `widths`, in panel DIPs: a row's cards
/// side by side, a column's each against the panel's side toward the bar.
pub(super) fn card_box(widths: &[f32], index: usize, layout: CardLayout, grown: CardRows) -> LogicalRect {
    let step = index as f32;
    let height = card_height(grown);
    let before: f32 = (0..index).map(|earlier| width_at(widths, earlier)).sum();
    let below = PADDING + step * (height + GAP);
    let (left, top) = match layout {
        CardLayout::Row => (PADDING + before + step * GAP, PADDING),
        CardLayout::Column => (PADDING, below),
        // Both widths are whole device pixels, so the gap is too.
        CardLayout::RightColumn => (PADDING + widest(widths) - width_at(widths, index), below),
    };
    LogicalRect {
        left,
        top,
        right: left + width_at(widths, index),
        bottom: top + height,
    }
}

/// The "New window" row under cards of `widths` on a panel `width` wide.
pub(super) fn new_window_box(widths: &[f32], layout: CardLayout, width: f32, grown: CardRows) -> LogicalRect {
    let top = card_box(widths, widths.len().max(1) - 1, layout, grown).bottom + GAP;
    LogicalRect {
        left: PADDING,
        top,
        right: width - PADDING,
        bottom: top + NEW_WINDOW_ROW,
    }
}

/// The narrowest a card may be whose toolbar's buttons take `toolbar`.
pub(super) fn least_card_width(toolbar: f32) -> f32 {
    NARROWEST_CARD.max(toolbar + 2.0 * PADDING)
}

/// A card's well.
pub(super) fn well_of(card: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: card.left + PADDING,
        top: card.top + WELL_TOP,
        right: card.right - PADDING,
        bottom: card.top + WELL_BOTTOM,
    }
}

/// A card's title row, under its well.
pub(super) fn title_row_of(card: LogicalRect, rows: CardRows) -> LogicalRect {
    let height = TITLE_ROW + if rows.words { GROWN } else { 0.0 };
    LogicalRect {
        left: card.left,
        top: card.top + WELL_BOTTOM,
        right: card.right,
        bottom: card.top + WELL_BOTTOM + height,
    }
}

/// A card's toolbar row, under its title row, while the cards have one.
pub(super) fn toolbar_row_of(card: LogicalRect, rows: CardRows) -> Option<LogicalRect> {
    rows.toolbar.then_some(LogicalRect { top: card.bottom - TOOLBAR_ROW, ..card })
}

/// A card's close button, at its title row's end.
pub(super) fn close_of(card: LogicalRect) -> LogicalRect {
    let (right, top) = (card.right - PADDING, card.top + WELL_BOTTOM + (TITLE_ROW - CLOSE_SIDE) / 2.0);
    LogicalRect {
        left: right - CLOSE_SIDE,
        top,
        right,
        bottom: top + CLOSE_SIDE,
    }
}

/// Where the thumbnail of a source `source` DIPs large goes in `well`: inset
/// 2, its shape kept, never above its own size, centred, on device pixels.
pub fn thumbnail_fit(well: LogicalRect, source: LogicalSize, scale: DpiScale) -> LogicalRect {
    fit(well, source, scale, false)
}

/// Where a card's thumbnail goes in its `well`: as `thumbnail_fit` puts it,
/// and a side that falls short of the room by at most a device pixel takes
/// the room, up to the source's own size, so a card sized for its window
/// shows no hairline band.
pub(super) fn card_thumbnail(well: LogicalRect, source: LogicalSize, scale: DpiScale) -> LogicalRect {
    fit(well, source, scale, true)
}

fn fit(well: LogicalRect, source: LogicalSize, scale: DpiScale, snug: bool) -> LogicalRect {
    let pixel = scale.device_pixel();
    // The room inside the inset, its edges moved inward onto the pixel grid.
    let inward = |logical: f32, up: bool| whole_pixels(logical, pixel, up);
    let (left, top) = (
        inward(well.left + WELL_INSET, true),
        inward(well.top + WELL_INSET, true),
    );
    let (right, bottom) = (
        inward(well.right - WELL_INSET, false),
        inward(well.bottom - WELL_INSET, false),
    );
    let (room_width, room_height) = ((right - left).max(1), (bottom - top).max(1));
    let (source_width, source_height) = (
        (source.width / pixel).max(1.0),
        (source.height / pixel).max(1.0),
    );
    let shrink = (room_width as f32 / source_width)
        .min(room_height as f32 / source_height)
        .min(1.0);
    let width = ((source_width * shrink).floor() as i32).clamp(1, room_width);
    let height = ((source_height * shrink).floor() as i32).clamp(1, room_height);
    // Never past the source's own size, which no thumbnail outgrows.
    let snugged = |length: i32, room: i32, source: f32| match snug && room - length <= 1 {
        true => room.min(source.floor() as i32).max(length),
        false => length,
    };
    let (width, height) = (snugged(width, room_width, source_width), snugged(height, room_height, source_height));
    let fitted_left = left + (room_width - width) / 2;
    let fitted_top = top + (room_height - height) / 2;
    LogicalRect {
        left: scale.physical_to_logical(fitted_left),
        top: scale.physical_to_logical(fitted_top),
        right: scale.physical_to_logical(fitted_left + width),
        bottom: scale.physical_to_logical(fitted_top + height),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CardLayout, CardRows, card_box, card_thumbnail, card_width, cards_panel, close_of, least_card_width,
        new_window_box, thumbnail_fit, title_row_of, toolbar_row_of, well_of,
    };
    use crate::render::{DpiScale, LogicalRect, LogicalSize};

    const PLAIN: CardRows = CardRows { words: false, toolbar: false };
    const WORDS: CardRows = CardRows { words: true, toolbar: false };
    const WIDEST: [f32; 3] = [224.0; 3];
    const SCALES: [u32; 7] = [96, 120, 144, 168, 192, 216, 240];

    fn size(width: f32, height: f32) -> LogicalSize {
        LogicalSize { width, height }
    }

    #[test]
    fn a_row_and_a_column_size_their_panels_as_drawn() {
        assert_eq!(cards_panel(&WIDEST[..1], CardLayout::Row, PLAIN, true), size(240.0, 212.0));
        assert_eq!(cards_panel(&[], CardLayout::Row, PLAIN, true), size(240.0, 212.0), "no card is one widest card");
        assert_eq!(cards_panel(&WIDEST, CardLayout::Row, PLAIN, true), size(16.0 + 3.0 * 224.0 + 16.0, 212.0));
        assert_eq!(
            cards_panel(&WIDEST[..2], CardLayout::Column, PLAIN, true),
            size(240.0, 16.0 + 2.0 * 156.0 + 8.0 + 40.0)
        );
        let panel = cards_panel(&WIDEST[..2], CardLayout::Column, PLAIN, true);
        let row = new_window_box(&WIDEST[..2], CardLayout::Column, panel.width, PLAIN);
        assert_eq!(row.bottom + 8.0, panel.height);
        assert_eq!(card_box(&WIDEST, 1, CardLayout::Row, PLAIN).left, 8.0 + 232.0);
    }

    #[test]
    fn without_a_new_window_row_the_panel_closes_up_by_exactly_its_room() {
        for grown in [PLAIN, WORDS] {
            for layout in [CardLayout::Row, CardLayout::Column, CardLayout::RightColumn] {
                for count in 1..=3 {
                    let (with, without) = (cards_panel(&WIDEST[..count], layout, grown, true), cards_panel(&WIDEST[..count], layout, grown, false));
                    assert_eq!(with.width, without.width, "{layout:?} {count}: the width stays");
                    assert_eq!(with.height - without.height, 8.0 + 32.0, "{layout:?} {count}: the gap and the row");
                }
            }
        }
        assert_eq!(cards_panel(&WIDEST[..1], CardLayout::Row, PLAIN, false), size(240.0, 8.0 + 156.0 + 8.0));
        assert_eq!(cards_panel(&WIDEST[..2], CardLayout::Column, PLAIN, false), size(240.0, 16.0 + 2.0 * 156.0 + 8.0));
        let last = card_box(&WIDEST[..2], 1, CardLayout::Column, PLAIN);
        assert_eq!(last.bottom + 8.0, cards_panel(&WIDEST[..2], CardLayout::Column, PLAIN, false).height, "the last card ends the panel");
    }

    #[test]
    fn a_grown_title_row_adds_12_to_every_card_and_keeps_the_wells() {
        assert_eq!(cards_panel(&WIDEST, CardLayout::Row, WORDS, true).height, 224.0);
        assert_eq!(cards_panel(&WIDEST[..2], CardLayout::Column, WORDS, true), size(240.0, 16.0 + 2.0 * 168.0 + 8.0 + 40.0));
        let (card, grown) = (card_box(&WIDEST, 1, CardLayout::Column, PLAIN), card_box(&WIDEST, 1, CardLayout::Column, WORDS));
        assert_eq!((grown.top, grown.height()), (8.0 + 176.0, 168.0));
        assert_eq!(title_row_of(grown, WORDS).height(), 44.0);
        assert_eq!(title_row_of(card, PLAIN).height(), 32.0);
        assert_eq!(well_of(card_box(&WIDEST, 0, CardLayout::Row, WORDS)), well_of(card_box(&WIDEST, 0, CardLayout::Row, PLAIN)));
        let panel = cards_panel(&WIDEST[..2], CardLayout::Column, WORDS, true);
        assert_eq!(new_window_box(&WIDEST[..2], CardLayout::Column, panel.width, WORDS).bottom + 8.0, panel.height);
    }

    #[test]
    fn a_toolbar_adds_its_32_row_under_the_title_row_of_every_card() {
        let both = CardRows { words: true, toolbar: true };
        assert_eq!(cards_panel(&WIDEST[..2], CardLayout::Row, both, true).height, 212.0 + 12.0 + 32.0);
        let card = card_box(&WIDEST, 1, CardLayout::Column, both);
        assert_eq!(card.height(), 156.0 + 12.0 + 32.0);
        let (title, toolbar) = (title_row_of(card, both), toolbar_row_of(card, both).expect("a row"));
        assert_eq!((title.bottom, toolbar.top, toolbar.bottom), (toolbar.top, title.bottom, card.bottom));
        assert_eq!(toolbar.height(), 32.0);
        assert_eq!(toolbar_row_of(card, WORDS), None);
        assert_eq!(WORDS.with(CardRows { words: false, toolbar: true }), both);
    }

    #[test]
    fn a_thumbnail_stays_inside_its_well_keeps_its_shape_and_never_grows() {
        for dots in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let well = well_of(card_box(&WIDEST, 2, CardLayout::Row, PLAIN));
            for source in [size(1920.0, 1080.0), size(400.0, 1200.0), size(90.0, 40.0)] {
                let fit = thumbnail_fit(well, source, scale);
                assert!(fit.left >= well.left + 2.0 && fit.right <= well.right - 2.0);
                assert!(fit.top >= well.top + 2.0 && fit.bottom <= well.bottom - 2.0);
                assert!(fit.width() <= source.width + scale.device_pixel());
                let pixel = |logical: f32| (logical * dots as f32 / 96.0).round();
                for edge in [fit.left, fit.top, fit.right, fit.bottom] {
                    let physical = edge * dots as f32 / 96.0;
                    assert!((physical - pixel(edge)).abs() < 0.01, "{dots} {edge}");
                }
            }
        }
        let small = thumbnail_fit(
            LogicalRect {
                left: 0.0,
                top: 0.0,
                right: 208.0,
                bottom: 128.0,
            },
            size(90.0, 40.0),
            DpiScale::from_dots_per_inch(96),
        );
        assert_eq!(
            (small.width(), small.height()),
            (90.0, 40.0),
            "true size, centred"
        );
        assert_eq!((small.left, small.top), (59.0, 44.0));
    }

    /// Whether `hole` spans its card's room across and down, to a device
    /// pixel, and sits on whole device pixels.
    fn spans(card: LogicalRect, hole: LogicalRect, scale: DpiScale) -> (bool, bool) {
        let pixel = scale.device_pixel();
        for edge in [hole.left, hole.top, hole.right, hole.bottom] {
            let physical = edge / pixel;
            assert!((physical - physical.round()).abs() < 0.01, "{edge} off the pixel grid");
        }
        let well = well_of(card);
        assert!(hole.left >= well.left + 2.0 - 0.01 && hole.right <= well.right - 2.0 + 0.01, "{hole:?} in {well:?}");
        assert!(hole.top >= well.top + 2.0 - 0.01 && hole.bottom <= well.bottom - 2.0 + 0.01, "{hole:?} in {well:?}");
        let near = |one: f32, other: f32| (one - other).abs() <= pixel + 0.001;
        (
            near(hole.left, well.left + 2.0) && near(hole.right, well.right - 2.0),
            near(hole.top, well.top + 2.0) && near(hole.bottom, well.bottom - 2.0),
        )
    }

    /// The width a lone card takes for a window `width` by `height` at
    /// `scale`, its box, and its thumbnail.
    fn lone(width: f32, height: f32, scale: DpiScale) -> (f32, LogicalRect, LogicalRect) {
        let source = size(width, height);
        let card_width = card_width(Some(source), least_card_width(0.0), scale);
        let card = card_box(&[card_width], 0, CardLayout::Row, PLAIN);
        (card_width, card, card_thumbnail(well_of(card), source, scale))
    }

    #[test]
    fn a_16_9_or_4_3_window_fills_a_card_of_its_own_shape_at_every_scale() {
        for dots in SCALES {
            let scale = DpiScale::from_dots_per_inch(dots);
            for (width, height) in [(1920.0, 1080.0), (2560.0, 1440.0), (1024.0, 768.0), (1680.0, 1050.0)] {
                let (card_width, card, hole) = lone(width, height, scale);
                assert!((168.0..224.0).contains(&card_width), "{dots} {width}x{height}: {card_width}");
                assert_eq!(spans(card, hole, scale), (true, true), "{dots} {width}x{height}: no band");
                let shown = hole.width() / hole.height();
                assert!((shown - width / height).abs() < 0.02, "{dots} {width}x{height}: its shape kept");
            }
        }
        assert_eq!(lone(1920.0, 1080.0, DpiScale::from_dots_per_inch(96)).0, 219.0);
        assert_eq!(lone(1024.0, 768.0, DpiScale::from_dots_per_inch(96)).0, 169.0);
    }

    #[test]
    fn only_a_window_past_the_card_s_range_shows_bands_on_one_axis() {
        for dots in SCALES {
            let scale = DpiScale::from_dots_per_inch(dots);
            let (wide, card, hole) = lone(3440.0, 1440.0, scale);
            assert_eq!(wide, 224.0, "{dots}: an ultra-wide window takes the widest card");
            assert_eq!(spans(card, hole, scale), (true, false), "{dots}: bands above and below only");
            let (tall, card, hole) = lone(600.0, 1200.0, scale);
            assert_eq!(tall, 168.0, "{dots}: a portrait window takes the narrowest card");
            assert_eq!(spans(card, hole, scale), (false, true), "{dots}: bands at the sides only");
        }
    }

    #[test]
    fn the_snug_fill_never_grows_a_thumbnail_past_its_source() {
        let well = LogicalRect { left: 0.0, top: 0.0, right: 210.0, bottom: 130.0 };
        let scale = DpiScale::from_dots_per_inch(96);
        let fit = card_thumbnail(well, size(205.0, 100.0), scale);
        assert_eq!((fit.width(), fit.height()), (205.0, 100.0), "a pixel short of the room stays its own size");
        let near = card_thumbnail(well, size(400.0, 245.0), scale);
        assert_eq!(near.width(), 206.0, "a larger source still fills the room");
    }

    #[test]
    fn a_window_of_no_known_size_takes_the_widest_card() {
        let scale = DpiScale::from_dots_per_inch(144);
        let least = least_card_width(0.0);
        for source in [None, Some(size(0.0, 0.0)), Some(size(800.0, 0.0)), Some(size(f32::NAN, 600.0))] {
            assert_eq!(card_width(source, least, scale), 224.0, "{source:?}");
        }
        assert_eq!(card_width(Some(size(90.0, 40.0)), least, scale), 168.0, "a tiny window never grows");
        assert_eq!(least_card_width(208.0), 224.0, "seven toolbar buttons keep the widest card");
    }

    #[test]
    fn a_mixed_row_lays_its_cards_side_by_side_and_each_follows_its_own_width() {
        let scale = DpiScale::from_dots_per_inch(120);
        let least = least_card_width(0.0);
        let widths: Vec<f32> = [size(1920.0, 1080.0), size(1024.0, 768.0), size(600.0, 1200.0), size(3440.0, 1440.0)]
            .into_iter()
            .map(|source| card_width(Some(source), least, scale))
            .chain([card_width(None, least, scale)])
            .collect();
        let panel = cards_panel(&widths, CardLayout::Row, PLAIN, true);
        assert!((panel.width - (16.0 + widths.iter().sum::<f32>() + 4.0 * 8.0)).abs() < 0.01);
        let cards: Vec<LogicalRect> = (0..widths.len()).map(|index| card_box(&widths, index, CardLayout::Row, PLAIN)).collect();
        for (index, pair) in cards.windows(2).enumerate() {
            assert!((pair[1].left - pair[0].right - 8.0).abs() < 0.01, "{index}: 8 apart");
            assert_eq!(pair[0].height(), pair[1].height(), "one thumbnail height in a row");
        }
        for (card, width) in cards.iter().zip(&widths) {
            assert!((card.width() - width).abs() < 0.01);
            let close = close_of(*card);
            assert_eq!((close.right, close.width()), (card.right - 8.0, 24.0), "the close button at its own card's end");
            assert_eq!(title_row_of(*card, PLAIN).right, card.right);
        }
        let column = cards_panel(&widths, CardLayout::Column, PLAIN, true);
        assert_eq!(column.width, 224.0 + 16.0, "a column is as wide as its widest card");
        assert_eq!(cards_panel(&widths, CardLayout::RightColumn, PLAIN, true), column);
        for (index, _) in widths.iter().enumerate() {
            let left = card_box(&widths, index, CardLayout::Column, PLAIN);
            let right = card_box(&widths, index, CardLayout::RightColumn, PLAIN);
            assert_eq!(left.left, 8.0, "{index}: beside a left bar, against the left");
            assert!((right.right - (column.width - 8.0)).abs() < 0.01, "{index}: beside a right bar, against the right");
            assert_eq!((left.width(), left.top), (right.width(), right.top));
        }
    }
}
