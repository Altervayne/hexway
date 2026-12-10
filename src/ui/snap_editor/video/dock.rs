//! Where the dock's transport row puts its parts: the readout at the left,
//! the frame back, play and frame forward centred in the row, and at the right
//! the mute toggle, a divider, the Mark start and Mark end buttons (each a key
//! hint, a label and a time) and Cut. Below 880 DIPs of window the readout
//! keeps only the current time and the divider goes. The right-hand parts come
//! in three tiers, the first that fits the room after the centred parts
//! taking it: whole, with the labels, the times and Cut's length as a time;
//! compact, with short labels, no times and Cut's length in seconds; tight,
//! the same with a bare letter for each key. So nothing overlaps at the
//! minimum width in any language. The timeline bar lies under the row. Widths
//! that follow words are handed in, measured, so the layout is pure.

// -- Crate Imports --
use super::timeline::TIMELINE_HEIGHT;
use crate::render::LogicalRect;
use crate::ui::controls::keycap_width;

/// The transport row's height.
pub const TRANSPORT_HEIGHT: f32 = 40.0;
/// The window width from which the readout shows the length too.
const WIDE_WINDOW: f32 = 880.0;
/// The room at the dock's sides, and the gap between neighbours.
const SIDE: f32 = 16.0;
const GAP: f32 = 4.0;
/// An icon button's side, and the primary play cell's.
const ICON_CELL: f32 = 28.0;
const PLAY_CELL: f32 = 32.0;
/// The divider's room: its hairline and 6 either side.
const DIVIDER_ROOM: f32 = 13.0;
/// A mark button's height, and the room round its parts and between them,
/// whole and otherwise.
const POINT_HEIGHT: f32 = 24.0;
const POINT_PADDING: (f32, f32) = (8.0, 5.0);
const POINT_GAP: (f32, f32) = (6.0, 4.0);
/// Cut's height, the room round its word, its glyph's side and the gap after.
const CUT_HEIGHT: f32 = 28.0;
const CUT_PADDING: f32 = 12.0;
pub const CUT_GLYPH: f32 = 14.0;
const CUT_GAP: f32 = 6.0;
/// The extra room before Cut, beyond the gap.
const CUT_LEAD: f32 = 6.0;

/// How much of the right-hand parts the row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockTier {
    Whole,
    Compact,
    Tight,
}

impl DockTier {
    /// The buttons show their labels in full, their times, and Cut its length
    /// as a time.
    pub fn whole(self) -> bool {
        self == DockTier::Whole
    }

    /// A key hint is a block, not a bare letter.
    pub fn blocks(self) -> bool {
        self != DockTier::Tight
    }
}

/// The words the row measures: their widths in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockWords {
    /// A time as the readout and the mark buttons show it.
    pub time: f32,
    pub key_in: f32,
    pub key_out: f32,
    /// The mark buttons' labels, whole and short.
    pub label_in: (f32, f32),
    pub label_out: (f32, f32),
    /// Cut's word as it reads now, whole and short.
    pub cut: (f32, f32),
}

/// Where the transport row's parts sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockBoxes {
    pub transport: LogicalRect,
    /// The room the readout has, from the dock's left to the centred parts.
    pub readout: LogicalRect,
    pub back: LogicalRect,
    pub play: LogicalRect,
    pub forward: LogicalRect,
    pub mute: LogicalRect,
    pub divider: Option<LogicalRect>,
    pub mark_in: PointBoxes,
    pub mark_out: PointBoxes,
    pub cut: LogicalRect,
    pub timeline: LogicalRect,
    /// The readout shows the length too.
    pub wide: bool,
    pub tier: DockTier,
}

/// A mark button: its whole box, the boxes of its key (a block unless tight),
/// of its label and, in the whole tier, of its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointBoxes {
    pub whole: LogicalRect,
    pub key: LogicalRect,
    pub label: LogicalRect,
    pub time: Option<LogicalRect>,
}

/// The right-hand parts of one tier.
struct RightParts {
    mute: LogicalRect,
    divider: Option<LogicalRect>,
    mark_in: PointBoxes,
    mark_out: PointBoxes,
    cut: LogicalRect,
}

/// The right-hand parts in `dock` as `tier` puts them. `row` makes a box of
/// a width and a height from a left edge, centred on the row.
fn right_parts(dock: LogicalRect, words: &DockWords, (tier, wide): (DockTier, bool), row: &dyn Fn(f32, f32, f32) -> LogicalRect) -> RightParts {
    let whole = tier.whole();
    let pick = |pair: (f32, f32)| if whole { pair.0 } else { pair.1 };
    let (padding, gap) = (pick(POINT_PADDING), pick(POINT_GAP));
    let cut_width = CUT_PADDING * 2.0 + CUT_GLYPH + CUT_GAP + pick(words.cut).ceil();
    let cut = row(dock.right - SIDE - cut_width, cut_width, CUT_HEIGHT);
    let point = |right: f32, key_text: f32, label: (f32, f32)| {
        let key = if tier.blocks() { keycap_width(key_text) } else { key_text.ceil() };
        let (label, time) = (pick(label).ceil(), if whole { words.time.ceil() } else { 0.0 });
        let width = padding * 2.0 + key + gap + label + if whole { gap + time } else { 0.0 };
        let outer = row(right - width, width, POINT_HEIGHT);
        let key_box = LogicalRect { left: outer.left + padding, right: outer.left + padding + key, ..outer };
        let label_box = LogicalRect { left: key_box.right + gap, right: key_box.right + gap + label, ..outer };
        let time_box = whole.then_some(LogicalRect { left: label_box.right + gap, right: outer.right - padding, ..outer });
        PointBoxes { whole: outer, key: key_box, label: label_box, time: time_box }
    };
    let mark_out = point(cut.left - GAP - CUT_LEAD, words.key_out, words.label_out);
    let mark_in = point(mark_out.whole.left - GAP, words.key_in, words.label_in);
    let divider = (wide && tier.blocks()).then(|| row(mark_in.whole.left - GAP - DIVIDER_ROOM, DIVIDER_ROOM, 20.0));
    let mute = row(divider.map_or(mark_in.whole.left, |divider| divider.left) - GAP - ICON_CELL, ICON_CELL, ICON_CELL);
    RightParts { mute, divider, mark_in, mark_out, cut }
}

/// The dock's parts in `dock`, whose right edge is the window's.
pub fn dock_boxes(dock: LogicalRect, words: &DockWords) -> DockBoxes {
    let wide = dock.right >= WIDE_WINDOW;
    let middle = dock.top + TRANSPORT_HEIGHT / 2.0;
    let rect = |left: f32, width: f32, height: f32| LogicalRect { left, top: middle - height / 2.0, right: left + width, bottom: middle + height / 2.0 };
    let transport = LogicalRect { bottom: dock.top + TRANSPORT_HEIGHT, ..dock };
    let centre = (dock.left + dock.right) / 2.0;
    let across = ICON_CELL + GAP + PLAY_CELL + GAP + ICON_CELL;
    let back = rect(centre - across / 2.0, ICON_CELL, ICON_CELL);
    let play = rect(back.right + GAP, PLAY_CELL, PLAY_CELL);
    let forward = rect(play.right + GAP, ICON_CELL, ICON_CELL);
    let tiers = [DockTier::Whole, DockTier::Compact, DockTier::Tight];
    let fits = |parts: &RightParts| parts.mute.left >= forward.right + GAP;
    let (tier, right) = tiers
        .iter()
        .map(|tier| (*tier, right_parts(dock, words, (*tier, wide), &rect)))
        .find(|(_, parts)| fits(parts))
        .unwrap_or_else(|| (DockTier::Tight, right_parts(dock, words, (DockTier::Tight, wide), &rect)));
    let readout = LogicalRect { left: dock.left + SIDE, right: back.left - SIDE, ..transport };
    let timeline = LogicalRect {
        left: dock.left + SIDE,
        top: dock.top + TRANSPORT_HEIGHT,
        right: dock.right - SIDE,
        bottom: dock.top + TRANSPORT_HEIGHT + TIMELINE_HEIGHT,
    };
    let RightParts { mute, divider, mark_in, mark_out, cut } = right;
    DockBoxes { transport, readout, back, play, forward, mute, divider, mark_in, mark_out, cut, timeline, wide, tier }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DockTier, DockWords, TRANSPORT_HEIGHT, dock_boxes};
    use crate::render::LogicalRect;

    const WORDS: DockWords = DockWords { time: 54.0, key_in: 5.0, key_out: 7.0, label_in: (58.0, 28.0), label_out: (52.0, 22.0), cut: (70.0, 60.0) };

    /// The dock of a window `width` across, 110 tall, from the rail's edge.
    fn dock(width: f32) -> LogicalRect {
        LogicalRect { left: 53.0, top: 400.0, right: width, bottom: 510.0 }
    }

    #[test]
    fn the_frame_buttons_and_play_are_centred_in_the_row_at_every_width() {
        for width in [720.0, 880.0, 1280.0, 1920.0] {
            let boxes = dock_boxes(dock(width), &WORDS);
            let middle = (boxes.back.left + boxes.forward.right) / 2.0;
            assert_eq!(middle, (53.0 + width) / 2.0, "{width}: the group's middle is the dock's");
            assert_eq!(boxes.play.width(), 32.0);
            assert_eq!((boxes.back.width(), boxes.forward.width()), (28.0, 28.0));
            assert_eq!((boxes.play.left - boxes.back.right, boxes.forward.left - boxes.play.right), (4.0, 4.0));
            assert_eq!((boxes.play.top + boxes.play.bottom) / 2.0, 400.0 + TRANSPORT_HEIGHT / 2.0, "centred on the row's height");
        }
    }

    #[test]
    fn the_room_picks_the_tier_and_a_tier_drops_the_times_the_blocks_and_the_divider_in_turn() {
        let tier = |width: f32| dock_boxes(dock(width), &WORDS).tier;
        assert_eq!((tier(1280.0), tier(880.0), tier(720.0)), (DockTier::Whole, DockTier::Compact, DockTier::Tight));
        let (whole, compact, tight) = (dock_boxes(dock(1280.0), &WORDS), dock_boxes(dock(880.0), &WORDS), dock_boxes(dock(720.0), &WORDS));
        assert!(whole.mark_in.time.is_some() && compact.mark_in.time.is_none() && tight.mark_in.time.is_none());
        assert!(whole.divider.is_some() && compact.divider.is_some() && tight.divider.is_none());
        assert_eq!((whole.mark_in.key.width(), compact.mark_in.key.width(), tight.mark_in.key.width()), (20.0, 20.0, 5.0));
        assert!(whole.wide && compact.wide && !tight.wide);
        assert!(compact.mark_in.whole.width() < whole.mark_in.whole.width() && compact.cut.width() < whole.cut.width());
    }

    #[test]
    fn the_right_parts_run_mute_divider_in_out_cut_to_16_from_the_edge_and_never_overlap() {
        for width in [720.0, 800.0, 880.0, 1000.0, 1280.0] {
            let boxes = dock_boxes(dock(width), &WORDS);
            assert_eq!(boxes.cut.right, width - 16.0);
            let row = [boxes.mute, boxes.mark_in.whole, boxes.mark_out.whole, boxes.cut];
            for pair in row.windows(2) {
                assert!(pair[0].right <= pair[1].left, "{width}: {pair:?}");
            }
            assert!(boxes.forward.right < boxes.mute.left, "{width}: the centred parts end before the right ones");
            assert!(boxes.readout.right <= boxes.back.left && boxes.readout.left == 69.0);
        }
    }

    #[test]
    fn the_timeline_lies_under_the_row_16_in_from_each_side_and_fills_the_dock() {
        let boxes = dock_boxes(dock(1280.0), &WORDS);
        assert_eq!(boxes.timeline, LogicalRect { left: 69.0, top: 440.0, right: 1264.0, bottom: 510.0 });
        assert_eq!(boxes.transport.bottom, 440.0);
    }

    #[test]
    fn a_mark_button_runs_its_key_its_label_and_in_the_whole_tier_its_time_inside_its_box() {
        let boxes = dock_boxes(dock(1280.0), &WORDS);
        let point = boxes.mark_out;
        let time = point.time.expect("the whole tier shows the time");
        assert_eq!(point.key.left, point.whole.left + 8.0);
        assert_eq!(point.label.left, point.key.right + 6.0);
        assert_eq!(time.left, point.label.right + 6.0);
        assert_eq!(time.right, point.whole.right - 8.0);
        assert_eq!(point.label.width(), 52.0);
        assert_eq!(point.whole.height(), 24.0);
        assert_eq!(boxes.cut.height(), 28.0);
        let compact = dock_boxes(dock(880.0), &WORDS).mark_out;
        assert_eq!(compact.label.width(), 22.0, "the short label");
        assert_eq!(compact.whole.right, compact.label.right + 5.0, "no time: the padding closes it");
    }
}
