//! Where the converter window's parts sit, in window DIPs, under a 40 DIP
//! title bar. The window opens at 680 x 460 and sizes down to 560 x 360. At the
//! minimum the category rail's column is 152 DIPs and the unit page's 368 from
//! x 172; a wider window gives the rail two fifths of what it gains, up to 232,
//! and the page the rest, which the fields, the unit buttons and Copy share.
//! A taller one than 400 spreads what it gains between the rows, the echo line
//! and Copy; under 400 the page keeps its places and the rail takes its compact
//! sizes. Every figure is a DIP; the frame scales them with the screen.

// -- Crate Imports --
use super::model::Side;
use crate::render::{LogicalRect, LogicalSize};

/// The size the window opens at, and the smallest it sizes to.
pub const CONVERTER_SIZE: LogicalSize = LogicalSize { width: 680.0, height: 460.0 };
pub const CONVERTER_MINIMUM_SIZE: LogicalSize = LogicalSize { width: 560.0, height: 360.0 };
/// The height from which the window has its full sizes; under it the rail and
/// the cards take their compact ones.
pub(super) const FULL_HEIGHT: f32 = 400.0;

/// The rail's column at the minimum width, the most it grows to, and the share
/// of the width past the minimum it takes.
const RAIL_MINIMUM: f32 = 152.0;
const RAIL_MAXIMUM: f32 = 232.0;
const RAIL_SHARE: f32 = 0.4;
/// The room between the page and the window's right edge, and between the
/// rail and the page.
const PAGE_MARGIN: f32 = 20.0;
/// The page's width at the minimum window, and the unit button's and Copy's
/// there; the button takes a third of the width past it.
const PAGE_MINIMUM_WIDTH: f32 = 368.0;
const UNIT_MINIMUM_WIDTH: f32 = 132.0;
/// The gap between a field and its unit button.
const UNIT_GAP: f32 = 12.0;

/// A row of a number field and its unit button.
const ROW_HEIGHT: f32 = 44.0;
/// The label above each row, and how far below its row a refusal's caption
/// starts.
const LABEL_HEIGHT: f32 = 14.0;
const LABEL_GAP: f32 = 6.0;
const CAPTION_GAP: f32 = 2.0;
pub(super) const CAPTION_HEIGHT: f32 = 16.0;

/// Swap, a square centred between the two rows.
const SWAP_SIDE: f32 = 32.0;

/// The echo line, and how far it moves down when a caption sits under To.
const ECHO_TOP: f32 = 244.0;
const ECHO_BELOW_CAPTION: f32 = 8.0;
pub(super) const ECHO_HEIGHT: f32 = 16.0;

/// Copy: at least as wide as the unit button, its right edge on the column's.
const COPY_TOP: f32 = 276.0;
pub(super) const COPY_HEIGHT: f32 = 32.0;
pub(super) const COPY_PADDING: f32 = 12.0;

/// The key hints, 16 above the window's foot.
pub(super) const HINTS_HEIGHT: f32 = 20.0;
pub(super) const HINTS_FOOT: f32 = 16.0;
pub(super) const HINT_GAP: f32 = 14.0;

/// Corners of fields and buttons in the premium style; the console's are
/// square.
pub(super) const PREMIUM_RADIUS: f32 = 6.0;

/// The rail's column in a window `width` wide.
pub(super) fn rail_width(width: f32) -> f32 {
    (RAIL_MINIMUM + (width - CONVERTER_MINIMUM_SIZE.width) * RAIL_SHARE).clamp(RAIL_MINIMUM, RAIL_MAXIMUM).floor()
}

/// The unit page's column and what a window's height gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageLayout {
    pub(super) left: f32,
    pub(super) right: f32,
    /// The height past the full one, whole DIPs.
    extra: f32,
    height: f32,
}

impl PageLayout {
    /// The page in a window of `size`.
    pub(super) fn of(size: LogicalSize) -> PageLayout {
        let left = rail_width(size.width) + PAGE_MARGIN;
        PageLayout {
            left,
            right: (size.width - PAGE_MARGIN).max(left),
            extra: (size.height - FULL_HEIGHT).max(0.0).floor(),
            height: size.height,
        }
    }

    pub(super) fn width(self) -> f32 {
        self.right - self.left
    }

    /// A unit button's width, and the left edge of it and of Copy.
    pub(super) fn unit_width(self) -> f32 {
        UNIT_MINIMUM_WIDTH + ((self.width() - PAGE_MINIMUM_WIDTH).max(0.0) / 3.0).floor()
    }

    fn unit_left(self) -> f32 {
        self.right - self.unit_width()
    }

    /// The top of a side's row.
    fn row_top(self, side: Side) -> f32 {
        match side {
            Side::From => 76.0 + (self.extra / 6.0).floor(),
            Side::To => 188.0 + (self.extra * 2.0 / 3.0).floor(),
        }
    }

    /// The label naming a side, above its row.
    pub(super) fn label(self, side: Side) -> LogicalRect {
        let top = self.row_top(side) - LABEL_HEIGHT - LABEL_GAP;
        LogicalRect { left: self.left, top, right: self.unit_left() - UNIT_GAP, bottom: top + LABEL_HEIGHT }
    }

    /// A side's number field.
    pub(super) fn field(self, side: Side) -> LogicalRect {
        let top = self.row_top(side);
        LogicalRect { left: self.left, top, right: self.unit_left() - UNIT_GAP, bottom: top + ROW_HEIGHT }
    }

    /// A side's unit button.
    pub(super) fn unit(self, side: Side) -> LogicalRect {
        LogicalRect { left: self.unit_left(), right: self.right, ..self.field(side) }
    }

    /// The caption under a side's field that says its text is not a number.
    pub(super) fn caption(self, side: Side) -> LogicalRect {
        let top = self.field(side).bottom + CAPTION_GAP;
        LogicalRect { left: self.left, top, right: self.right, bottom: top + CAPTION_HEIGHT }
    }

    /// Swap, centred on the page and between the rows.
    pub(super) fn swap(self) -> LogicalRect {
        let above = self.field(Side::From).bottom;
        let below = self.label(Side::To).top;
        let top = above + ((below - above - SWAP_SIDE) / 2.0).floor();
        let left = self.left + ((self.width() - SWAP_SIDE) / 2.0).floor();
        LogicalRect { left, top, right: left + SWAP_SIDE, bottom: top + SWAP_SIDE }
    }

    /// The echo line, lower when a caption sits under To.
    pub(super) fn echo(self, captioned: bool) -> LogicalRect {
        let top = ECHO_TOP + (self.extra * 5.0 / 6.0).floor() + if captioned { ECHO_BELOW_CAPTION } else { 0.0 };
        LogicalRect { left: self.left, top, right: self.right, bottom: top + ECHO_HEIGHT }
    }

    /// The top of Copy's line, which the density field shares.
    pub(super) fn copy_top(self) -> f32 {
        COPY_TOP + self.extra
    }

    /// Copy, `width` wide at least as wide as the unit button.
    pub(super) fn copy(self, width: f32) -> LogicalRect {
        let top = self.copy_top();
        LogicalRect { left: self.right - width.max(self.unit_width()), top, right: self.right, bottom: top + COPY_HEIGHT }
    }

    /// The key hints' row.
    pub(super) fn hints(self) -> LogicalRect {
        let bottom = self.height - HINTS_FOOT;
        LogicalRect { left: self.left, top: bottom - HINTS_HEIGHT, right: self.right, bottom }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PageLayout, rail_width};
    use crate::render::{LogicalRect, LogicalSize};
    use crate::ui::converter::Side;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    fn size(width: f32, height: f32) -> LogicalSize {
        LogicalSize { width, height }
    }

    #[test]
    fn at_the_minimum_width_and_a_height_of_360_or_400_every_part_sits_where_it_always_did() {
        for height in [360.0, 400.0] {
            let page = PageLayout::of(size(560.0, height));
            let wanted = format!("560 x {height}");
            assert_eq!(rail_width(560.0), 152.0);
            assert_eq!((page.left, page.right, page.width(), page.unit_width()), (172.0, 540.0, 368.0, 132.0), "{wanted}");
            assert_eq!(page.label(Side::From), rect(172.0, 56.0, 396.0, 70.0), "{wanted}");
            assert_eq!(page.label(Side::To), rect(172.0, 168.0, 396.0, 182.0), "{wanted}");
            assert_eq!(page.field(Side::From), rect(172.0, 76.0, 396.0, 120.0), "{wanted}");
            assert_eq!(page.field(Side::To), rect(172.0, 188.0, 396.0, 232.0), "{wanted}");
            assert_eq!(page.unit(Side::From), rect(408.0, 76.0, 540.0, 120.0), "{wanted}");
            assert_eq!(page.unit(Side::To), rect(408.0, 188.0, 540.0, 232.0), "{wanted}");
            assert_eq!(page.caption(Side::To), rect(172.0, 234.0, 540.0, 250.0), "{wanted}");
            assert_eq!(page.swap(), rect(340.0, 128.0, 372.0, 160.0), "{wanted}");
            assert_eq!(page.echo(false), rect(172.0, 244.0, 540.0, 260.0), "{wanted}");
            assert_eq!(page.echo(true), rect(172.0, 252.0, 540.0, 268.0), "{wanted}");
            assert_eq!(page.copy_top(), 276.0, "{wanted}");
            assert_eq!(page.copy(0.0), rect(408.0, 276.0, 540.0, 308.0), "{wanted}: at least a unit button");
            assert_eq!(page.copy(160.0), rect(380.0, 276.0, 540.0, 308.0), "{wanted}: a longer word widens it");
            assert_eq!(page.hints(), rect(172.0, height - 36.0, 540.0, height - 16.0), "{wanted}");
        }
    }

    #[test]
    fn at_the_opening_size_the_width_and_the_height_go_where_they_are_shared() {
        let page = PageLayout::of(size(680.0, 460.0));
        assert_eq!(rail_width(680.0), 200.0);
        assert_eq!((page.left, page.right, page.unit_width()), (220.0, 660.0, 156.0), "a unit button takes a third of the 72 gained");
        // 60 DIPs gained: a sixth above From, two thirds before To, five sixths before the echo, all before Copy.
        assert_eq!(page.field(Side::From), rect(220.0, 86.0, 492.0, 130.0));
        assert_eq!(page.unit(Side::From), rect(504.0, 86.0, 660.0, 130.0));
        assert_eq!(page.field(Side::To), rect(220.0, 228.0, 492.0, 272.0));
        assert_eq!(page.swap(), rect(424.0, 153.0, 456.0, 185.0));
        assert_eq!(page.echo(false), rect(220.0, 294.0, 660.0, 310.0));
        assert_eq!(page.echo(true), rect(220.0, 302.0, 660.0, 318.0));
        assert_eq!(page.copy_top(), 336.0);
        assert_eq!(page.copy(0.0), rect(504.0, 336.0, 660.0, 368.0));
        assert_eq!(page.hints(), rect(220.0, 424.0, 660.0, 444.0));
        let large = PageLayout::of(size(1000.0, 700.0));
        assert_eq!((large.left, large.right, large.unit_width()), (252.0, 980.0, 252.0));
    }

    #[test]
    fn the_rail_takes_two_fifths_of_the_width_past_the_minimum_to_a_cap() {
        assert_eq!([rail_width(520.0), rail_width(559.0), rail_width(560.0)], [152.0; 3], "never under the minimum's");
        assert_eq!((rail_width(563.0), rail_width(681.0)), (153.0, 200.0), "whole DIPs");
        assert_eq!((rail_width(700.0), rail_width(760.0), rail_width(3000.0)), (208.0, 232.0, 232.0));
    }

    #[test]
    fn from_360_to_1400_tall_the_page_runs_top_to_bottom_without_overlap_with_the_echo_between_the_rows_and_copy() {
        for width in [560.0, 680.0, 1000.0] {
            for height in (360..=1400).map(|height| height as f32) {
                let page = PageLayout::of(size(width, height));
                for captioned in [false, true] {
                    let mut chain = vec![
                        ("label From", page.label(Side::From)),
                        ("field From", page.field(Side::From)),
                        ("label To", page.label(Side::To)),
                        ("field To", page.field(Side::To)),
                    ];
                    if captioned {
                        chain.push(("caption To", page.caption(Side::To)));
                    }
                    chain.extend([("echo", page.echo(captioned)), ("Copy", page.copy(0.0)), ("hints", page.hints())]);
                    for pair in chain.windows(2) {
                        assert!(pair[0].1.bottom <= pair[1].1.top, "{width} x {height} {captioned}: {} over {}", pair[0].0, pair[1].0);
                    }
                    let swap = page.swap();
                    assert!(page.field(Side::From).bottom <= swap.top && swap.bottom <= page.label(Side::To).top, "{width} x {height}: Swap between the rows");
                }
            }
        }
    }
}
