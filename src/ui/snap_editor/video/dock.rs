//! Where the dock's transport row puts its parts: the readout at the left,
//! the frame back, play and frame forward centred in the row, and at the right
//! the mute toggle, a divider, the in and out times with their keys, and Cut.
//! Below 880 DIPs of window the readout keeps only the current time, the
//! divider goes and the in and out keys lose their blocks, so nothing
//! overlaps at the minimum width. The timeline bar lies under the row. Widths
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
/// A cut point's height, and the room round its time and its key, wide and
/// narrow.
const POINT_HEIGHT: f32 = 24.0;
const POINT_PADDING: (f32, f32) = (6.0, 4.0);
const POINT_GAP: (f32, f32) = (6.0, 4.0);
/// Cut's height, the room round its word, its glyph's side and the gap after.
const CUT_HEIGHT: f32 = 28.0;
const CUT_PADDING: f32 = 12.0;
pub const CUT_GLYPH: f32 = 14.0;
const CUT_GAP: f32 = 6.0;
/// The extra room before Cut, beyond the gap.
const CUT_LEAD: f32 = 6.0;

/// The words the row measures: their widths in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockWords {
    /// A time as the readout and the cut points show it.
    pub time: f32,
    pub key_in: f32,
    pub key_out: f32,
    pub cut: f32,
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
    /// The readout shows the length and the keys have blocks.
    pub wide: bool,
}

/// A cut point: its whole box, the box of its key (a block when wide) and
/// of its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointBoxes {
    pub whole: LogicalRect,
    pub key: LogicalRect,
    pub time: LogicalRect,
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
    let pick = |pair: (f32, f32)| if wide { pair.0 } else { pair.1 };
    let cut_width = CUT_PADDING * 2.0 + CUT_GLYPH + CUT_GAP + words.cut.ceil();
    let cut = rect(dock.right - SIDE - cut_width, cut_width, CUT_HEIGHT);
    let point = |right: f32, key_text: f32| {
        let key = if wide { keycap_width(key_text) } else { key_text.ceil() };
        let width = pick(POINT_PADDING) * 2.0 + key + pick(POINT_GAP) + words.time.ceil();
        let whole = rect(right - width, width, POINT_HEIGHT);
        let key_box = LogicalRect { left: whole.left + pick(POINT_PADDING), right: whole.left + pick(POINT_PADDING) + key, ..whole };
        PointBoxes { whole, key: key_box, time: LogicalRect { left: key_box.right + pick(POINT_GAP), right: whole.right - pick(POINT_PADDING), ..whole } }
    };
    let mark_out = point(cut.left - GAP - CUT_LEAD, words.key_out);
    let mark_in = point(mark_out.whole.left - GAP, words.key_in);
    let divider = wide.then(|| rect(mark_in.whole.left - GAP - DIVIDER_ROOM, DIVIDER_ROOM, 20.0));
    let mute = rect(divider.map_or(mark_in.whole.left, |divider| divider.left) - GAP - ICON_CELL, ICON_CELL, ICON_CELL);
    let readout = LogicalRect { left: dock.left + SIDE, right: back.left - SIDE, ..transport };
    let timeline = LogicalRect {
        left: dock.left + SIDE,
        top: dock.top + TRANSPORT_HEIGHT,
        right: dock.right - SIDE,
        bottom: dock.top + TRANSPORT_HEIGHT + TIMELINE_HEIGHT,
    };
    DockBoxes { transport, readout, back, play, forward, mute, divider, mark_in, mark_out, cut, timeline, wide }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DockWords, TRANSPORT_HEIGHT, dock_boxes};
    use crate::render::LogicalRect;

    const WORDS: DockWords = DockWords { time: 54.0, key_in: 5.0, key_out: 7.0, cut: 24.0 };

    /// The dock of a window `width` across, 96 tall, from the rail's edge.
    fn dock(width: f32) -> LogicalRect {
        LogicalRect { left: 53.0, top: 400.0, right: width, bottom: 496.0 }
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
    fn below_880_the_length_the_divider_and_the_key_blocks_go() {
        let narrow = dock_boxes(dock(720.0), &WORDS);
        let wide = dock_boxes(dock(880.0), &WORDS);
        assert!(!narrow.wide && wide.wide);
        assert!(narrow.divider.is_none() && wide.divider.is_some());
        assert_eq!(narrow.mark_in.key.width(), 5.0, "the letter alone");
        assert_eq!(wide.mark_in.key.width(), 20.0, "a block of the keycap's least width");
        assert!(narrow.mark_in.whole.width() < wide.mark_in.whole.width());
    }

    #[test]
    fn the_right_parts_run_mute_divider_in_out_cut_to_16_from_the_edge_and_never_overlap() {
        for width in [720.0, 880.0, 1280.0] {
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
        assert_eq!(boxes.timeline, LogicalRect { left: 69.0, top: 440.0, right: 1264.0, bottom: 496.0 });
        assert_eq!(boxes.transport.bottom, 440.0);
    }

    #[test]
    fn a_point_s_time_follows_its_key_inside_its_box() {
        let boxes = dock_boxes(dock(1280.0), &WORDS);
        let point = boxes.mark_out;
        assert_eq!(point.key.left, point.whole.left + 6.0);
        assert_eq!(point.time.left, point.key.right + 6.0);
        assert_eq!(point.time.right, point.whole.right - 6.0);
        assert_eq!(point.whole.height(), 24.0);
        assert_eq!(boxes.cut.height(), 28.0);
    }
}
