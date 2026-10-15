//! Where an app's badges sit on a window button, in the bar's own terms so
//! one rule serves all four edges. The overlay icon takes the icon's
//! lane-side end corner: 16 DIP on plates 40 or more across, else 12, its
//! end edge 4 past the icon's end and never closer than 2 to the plate's
//! end, its lane-side edge 2 past the icon's and never closer than 1 to the
//! lane, its origin on the device grid. The attention pip keeps the far-side
//! start corner, so the pip, the corner and the lane never meet. Progress
//! runs in the running marks' lane, the plate's length less 6 at each end
//! (8 on a labelled button), in whole device pixels, centred as the marks
//! are. A Wide bar's app row is placed as on a bottom bar, its overlay at
//! 16; its window rows take a 12 overlay before their end. The overflow
//! tile's 6 DIP disc sits 4 in from its far-side end corner.

// -- Crate Imports --
use super::marks::{LANE_INSET, LANE_THICKNESS, device_length, lane_rect, main_center, slot_icon_rect};
use super::call_plates::CallShown;
use super::progress_lane::ProgressShown;
use crate::config::DockEdge;
use crate::render::{DpiScale, LogicalRect};

/// An app's overlay icon as a button shows it: the take of the role its
/// book belongs to, the book's sequence of the newest, and the one before it
/// on the same window, shown until the newest is decoded. A book starts its
/// sequences again at each take, so both name a picture only with the take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayShown {
    pub epoch: u64,
    pub sequence: u64,
    pub previous: Option<u64>,
}

/// What an app's badges show on one button or row, and the call its
/// windows make there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotBadge {
    pub overlay: Option<OverlayShown>,
    pub progress: Option<ProgressShown>,
    pub call: Option<CallShown>,
}

/// What the bar's badges draw with: whether overlays show (Focus and
/// Windows' own switch hide them), whether unknown lengths stand still, and
/// the second's place they step to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgeLook {
    pub overlays: bool,
    pub still: bool,
    pub step: u8,
}

impl Default for BadgeLook {
    fn default() -> BadgeLook {
        BadgeLook { overlays: true, still: true, step: 0 }
    }
}

impl BadgeLook {
    /// The overlay `badge` draws: its own, unless overlays hide.
    pub(in crate::ui) fn overlay_of(self, badge: SlotBadge) -> Option<OverlayShown> {
        badge.overlay.filter(|_| self.overlays)
    }
}

/// The overlay's side on a Wide bar's app row.
const WIDE_OVERLAY: f32 = 16.0;
/// The overlay's side at a Wide bar's window row's end, and the row's end
/// inset.
const ROW_OVERLAY: f32 = 12.0;
const ROW_END: f32 = 12.0;
/// The overflow tile's disc, and how far in from the tile's corner it sits.
const DISC: f32 = 6.0;
const DISC_INSET: f32 = 4.0;

/// The key the overlay picture of `sequence` in the book of the take
/// `epoch`, at `pixels`, is kept under, apart from every icon and tray
/// picture.
pub fn overlay_picture_key(epoch: u64, sequence: u64, pixels: u32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let numbers = epoch.to_le_bytes().into_iter().chain(sequence.to_le_bytes()).chain(pixels.to_le_bytes());
    for byte in b"badge".iter().copied().chain(numbers) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The overlay's side on a plate `cross` DIPs across the bar.
pub(in crate::ui) fn overlay_side(cross: f32) -> f32 {
    if cross >= 40.0 { 16.0 } else { 12.0 }
}

/// The overlay corner of `side` beside `icon` in `plate`, the bar on `edge`.
pub(in crate::ui) fn corner_rect(plate: LogicalRect, edge: DockEdge, icon: LogicalRect, side: f32, scale: DpiScale) -> LogicalRect {
    let lane = LANE_INSET + LANE_THICKNESS;
    let (left, top) = match edge {
        DockEdge::Bottom => ((icon.right + 4.0).min(plate.right - 2.0) - side, (icon.bottom + 2.0).min(plate.bottom - lane - 1.0) - side),
        DockEdge::Top => ((icon.right + 4.0).min(plate.right - 2.0) - side, (icon.top - 2.0).max(plate.top + lane + 1.0)),
        DockEdge::Left => ((icon.left - 2.0).max(plate.left + lane + 1.0), (icon.bottom + 4.0).min(plate.bottom - 2.0) - side),
        DockEdge::Right => ((icon.right + 2.0).min(plate.right - lane - 1.0) - side, (icon.bottom + 4.0).min(plate.bottom - 2.0) - side),
    };
    let (mut left, mut top) = (scale.snap(left), scale.snap(top));
    // The snap may bring it a fraction of a pixel nearer the lane: it moves
    // away by whole pixels until it is 1 DIP clear.
    let (pixel, lane_edge) = (scale.device_pixel(), LANE_INSET + device_length(LANE_THICKNESS, scale));
    let short = |clearance: f32| clearance < 1.0 - 0.001;
    for _ in 0..2 {
        match edge {
            DockEdge::Bottom if short(plate.bottom - lane_edge - (top + side)) => top -= pixel,
            DockEdge::Top if short(top - (plate.top + lane_edge)) => top += pixel,
            DockEdge::Left if short(left - (plate.left + lane_edge)) => left += pixel,
            DockEdge::Right if short(plate.right - lane_edge - (left + side)) => left -= pixel,
            _ => break,
        }
    }
    LogicalRect { left, top, right: left + side, bottom: top + side }
}

/// The overlay corner of a window button's `plate` on a bar on `edge`: a
/// Wide bar's app row takes it as a bottom bar would, at 16.
pub(in crate::ui) fn slot_corner(plate: LogicalRect, edge: DockEdge, wide: bool, labelled: bool, scale: DpiScale) -> LogicalRect {
    let icon = slot_icon_rect(plate, edge, labelled);
    let cross = if edge.is_horizontal() { plate.height() } else { plate.width() };
    let (edge, side) = if wide { (DockEdge::Bottom, WIDE_OVERLAY) } else { (edge, overlay_side(cross)) };
    corner_rect(plate, edge, icon, side, scale)
}

/// The overlay at the end of a Wide bar's window `row`, centred across it,
/// before the row's end inset.
pub(in crate::ui) fn row_end_overlay(row: LogicalRect, scale: DpiScale) -> LogicalRect {
    let (left, top) = (scale.snap(row.right - ROW_END - ROW_OVERLAY), scale.snap((row.top + row.bottom) / 2.0 - ROW_OVERLAY / 2.0));
    LogicalRect { left, top, right: left + ROW_OVERLAY, bottom: top + ROW_OVERLAY }
}

/// The overflow tile's disc: the corner away from the screen's edge, at the
/// tile's end.
pub(in crate::ui) fn overflow_disc(plate: LogicalRect, edge: DockEdge, scale: DpiScale) -> LogicalRect {
    let far = DISC_INSET + DISC;
    let (left, top) = match edge {
        DockEdge::Bottom => (plate.right - far, plate.top + DISC_INSET),
        DockEdge::Top | DockEdge::Left => (plate.right - far, plate.bottom - far),
        DockEdge::Right => (plate.left + DISC_INSET, plate.bottom - far),
    };
    let (left, top) = (scale.snap(left), scale.snap(top));
    LogicalRect { left, top, right: left + DISC, bottom: top + DISC }
}

/// A progress lane: its track, its length in device pixels, and whether it
/// runs across the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct LaneTrack {
    pub(in crate::ui) rect: LogicalRect,
    pub(in crate::ui) pixels: u32,
    pub(in crate::ui) horizontal: bool,
}

/// The progress lane of a button.
pub(in crate::ui) fn button_lane(plate: LogicalRect, edge: DockEdge, labelled: bool, scale: DpiScale) -> LaneTrack {
    let inset = if labelled { 8.0 } else { 6.0 };
    let along = if edge.is_horizontal() { plate.width() } else { plate.height() };
    let pixels = scale.logical_to_physical(along - inset * 2.0).max(1) as u32;
    let length = pixels as f32 * scale.device_pixel();
    let thickness = device_length(LANE_THICKNESS, scale);
    let rect = lane_rect(plate, edge, main_center(plate, edge, scale), length, LANE_INSET, thickness);
    LaneTrack { rect, pixels, horizontal: edge.is_horizontal() }
}

/// The progress lane of a window button's `plate`: a Wide bar's app row
/// lays it under the words.
pub(in crate::ui) fn slot_lane(plate: LogicalRect, edge: DockEdge, wide: bool, labelled: bool, scale: DpiScale) -> LaneTrack {
    if wide { wide_lane(plate, scale) } else { button_lane(plate, edge, labelled, scale) }
}

/// A lane laid along a row, as on a bottom bar: from `left` to `right`, its
/// bottom 2 above the row's.
pub(in crate::ui) fn row_lane(row: LogicalRect, left: f32, right: f32, scale: DpiScale) -> LaneTrack {
    let pixels = scale.logical_to_physical(right - left).max(1) as u32;
    let left = scale.snap(left);
    let thickness = device_length(LANE_THICKNESS, scale);
    let bottom = row.bottom - LANE_INSET;
    let rect = LogicalRect { left, top: bottom - thickness, right: left + pixels as f32 * scale.device_pixel(), bottom };
    LaneTrack { rect, pixels, horizontal: true }
}

/// The lane of an app's row on a Wide bar: under the words, from 40 to the
/// row's end less 12.
pub(in crate::ui) fn wide_lane(row: LogicalRect, scale: DpiScale) -> LaneTrack {
    row_lane(row, row.left + 40.0, row.right - 12.0, scale)
}

/// The lane of a hive member's row: from its title's start to 12 before the
/// hive's rail.
pub(in crate::ui) fn member_lane(row: LogicalRect, scale: DpiScale) -> LaneTrack {
    row_lane(row, row.left + 52.0, row.right - 3.0 - 12.0, scale)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BadgeLook, LaneTrack, OverlayShown, SlotBadge, button_lane, corner_rect, member_lane, overflow_disc, overlay_picture_key,
        overlay_side, row_end_overlay, slot_corner, slot_lane, wide_lane,
    };
    use crate::config::DockEdge;
    use crate::render::{DpiScale, LogicalRect};
    use crate::ui::bar::tray_picture_key;
    use crate::ui::bar::window_list::marks::{pip_rect, slot_icon_rect};

    const EDGES: [DockEdge; 4] = [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right];

    fn plate(edge: DockEdge, cross: f32, length: f32) -> LogicalRect {
        let (width, height) = if edge.is_horizontal() { (length, cross) } else { (cross, length) };
        LogicalRect { left: 100.0, top: 4.0, right: 100.0 + width, bottom: 4.0 + height }
    }

    fn overlaps(first: LogicalRect, second: LogicalRect) -> bool {
        first.left < second.right && second.left < first.right && first.top < second.bottom && second.top < first.bottom
    }

    fn inside(inner: LogicalRect, outer: LogicalRect) -> bool {
        inner.left >= outer.left && inner.right <= outer.right && inner.top >= outer.top && inner.bottom <= outer.bottom
    }

    fn corner(edge: DockEdge, cross: f32, length: f32, labelled: bool) -> LogicalRect {
        let plate = plate(edge, cross, length);
        let icon = slot_icon_rect(plate, edge, labelled);
        corner_rect(plate, edge, icon, overlay_side(cross), DpiScale::from_dots_per_inch(96))
    }

    fn local(rect: LogicalRect) -> (f32, f32, f32, f32) {
        (rect.left - 100.0, rect.top - 4.0, rect.right - 100.0, rect.bottom - 4.0)
    }

    #[test]
    fn the_corner_sits_where_the_mockup_measures_it() {
        assert_eq!(local(corner(DockEdge::Bottom, 40.0, 40.0, false)), (20.0, 18.0, 36.0, 34.0));
        assert_eq!(local(corner(DockEdge::Bottom, 32.0, 32.0, false)), (18.0, 14.0, 30.0, 26.0));
        assert_eq!(local(corner(DockEdge::Bottom, 40.0, 168.0, true)), (20.0, 18.0, 36.0, 34.0), "follows the icon at 8");
        let top = local(corner(DockEdge::Top, 40.0, 40.0, false));
        assert_eq!((top.0, top.1), (20.0, 6.0), "the icon's top-right, clear of the lane");
        let left = local(corner(DockEdge::Left, 40.0, 40.0, false));
        assert_eq!((left.0, left.3), (6.0, 36.0), "the icon's bottom-left");
        let right = local(corner(DockEdge::Right, 40.0, 40.0, false));
        assert_eq!((right.2, right.3), (34.0, 36.0), "the icon's bottom-right");
    }

    #[test]
    fn the_pip_the_corner_and_the_lane_never_meet() {
        for edge in EDGES {
            for dpi in [96, 120, 144, 168, 192] {
                let scale = DpiScale::from_dots_per_inch(dpi);
                for cross in [48.0, 40.0, 32.0, 28.0] {
                    for (length, labelled) in [(cross, false), (44.0, false), (96.0, true), (168.0, true)] {
                        if labelled && !edge.is_horizontal() {
                            continue;
                        }
                        let plate = plate(edge, cross, length);
                        let icon = slot_icon_rect(plate, edge, labelled);
                        let corner = corner_rect(plate, edge, icon, overlay_side(cross), scale);
                        let lane = button_lane(plate, edge, labelled, scale).rect;
                        let pip = pip_rect(plate, edge);
                        let case = format!("{edge:?} {dpi} {cross} {length}");
                        assert!(inside(corner, plate) && inside(lane, plate), "{case}");
                        assert!(!overlaps(corner, lane), "{case}: corner and lane");
                        assert!(!overlaps(corner, pip), "{case}: corner and pip");
                        assert!(!overlaps(pip, lane), "{case}: pip and lane");
                    }
                }
            }
        }
    }

    #[test]
    fn the_lane_is_whole_device_pixels_less_6_each_end_or_8_labelled() {
        let scale = DpiScale::from_dots_per_inch(96);
        let LaneTrack { rect: lane, pixels, .. } = button_lane(plate(DockEdge::Bottom, 40.0, 40.0), DockEdge::Bottom, false, scale);
        assert_eq!((lane.left - 100.0, lane.right - 100.0, lane.top - 4.0, lane.bottom - 4.0, pixels), (6.0, 34.0, 35.0, 38.0, 28));
        let labelled = button_lane(plate(DockEdge::Bottom, 40.0, 168.0), DockEdge::Bottom, true, scale).pixels;
        assert_eq!(labelled, 152);
        for dpi in [120, 144, 168] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let LaneTrack { rect: lane, pixels, .. } = button_lane(plate(DockEdge::Left, 40.0, 44.0), DockEdge::Left, false, scale);
            assert!((lane.height() / scale.device_pixel() - pixels as f32).abs() < 0.01);
        }
    }

    #[test]
    fn at_fractional_scales_the_corner_stays_1_dip_clear_of_the_lane_and_on_the_grid() {
        for dpi in [120, 144, 168] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            for edge in EDGES {
                for cross in [48.0, 40.0, 32.0, 28.0] {
                    for length in [cross, 44.0] {
                        let plate = plate(edge, cross, length);
                        let icon = slot_icon_rect(plate, edge, false);
                        let corner = corner_rect(plate, edge, icon, overlay_side(cross), scale);
                        let lane = button_lane(plate, edge, false, scale).rect;
                        let clearance = match edge {
                            DockEdge::Bottom => lane.top - corner.bottom,
                            DockEdge::Top => corner.top - lane.bottom,
                            DockEdge::Left => corner.left - lane.right,
                            DockEdge::Right => lane.left - corner.right,
                        };
                        let case = format!("{edge:?} {dpi} {cross} {length}");
                        assert!(clearance >= 1.0 - 0.001, "{case}: {clearance}");
                        for at in [corner.left, corner.top] {
                            let pixels = at / scale.device_pixel();
                            assert!((pixels - pixels.round()).abs() < 0.001, "{case}: {at} off the grid");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_s_lane_starts_on_the_device_grid_whatever_the_row() {
        let scale = DpiScale::from_dots_per_inch(120);
        let row = LogicalRect { left: 100.3, top: 4.0, right: 340.3, bottom: 44.0 };
        for lane in [wide_lane(row, scale), member_lane(row, scale)] {
            for at in [lane.rect.left, lane.rect.right] {
                let pixels = at / scale.device_pixel();
                assert!((pixels - pixels.round()).abs() < 0.001, "{at} off the grid");
            }
            assert!((lane.rect.width() / scale.device_pixel() - lane.pixels as f32).abs() < 0.001);
        }
        assert_eq!(wide_lane(row, scale).rect.left, 140.0, "140.3 snaps to the nearest pixel");
    }

    #[test]
    fn a_wide_row_s_lane_starts_at_40_and_a_member_row_s_at_52() {
        let row = LogicalRect { left: 100.0, top: 4.0, right: 340.0, bottom: 44.0 };
        let scale = DpiScale::from_dots_per_inch(96);
        let wide = wide_lane(row, scale);
        assert_eq!((wide.rect.left, wide.rect.right, wide.rect.top, wide.rect.bottom), (140.0, 328.0, 39.0, 42.0));
        let member = member_lane(row, scale);
        assert_eq!((member.rect.left, member.rect.right, member.pixels), (152.0, 325.0, 173));
        assert!(wide.horizontal && member.horizontal);
    }

    #[test]
    fn a_button_s_overlay_is_16_on_plates_40_across_and_12_below_on_every_edge() {
        let scale = DpiScale::from_dots_per_inch(96);
        let side = |edge: DockEdge, cross: f32, length: f32| {
            let corner = slot_corner(plate(edge, cross, length), edge, false, false, scale);
            assert_eq!(corner.width(), corner.height());
            corner.width()
        };
        for edge in EDGES {
            assert_eq!((side(edge, 40.0, 32.0), side(edge, 32.0, 44.0), side(edge, 48.0, 48.0)), (16.0, 12.0, 16.0), "{edge:?}");
        }
        let bottom = slot_corner(plate(DockEdge::Bottom, 40.0, 40.0), DockEdge::Bottom, false, false, scale);
        assert_eq!(local(bottom), (20.0, 18.0, 36.0, 34.0));
    }

    #[test]
    fn a_wide_row_takes_its_overlay_as_a_bottom_bar_would_at_16() {
        let scale = DpiScale::from_dots_per_inch(96);
        let row = LogicalRect { left: 100.0, top: 4.0, right: 340.0, bottom: 36.0 };
        for edge in [DockEdge::Left, DockEdge::Right] {
            let icon = slot_icon_rect(row, edge, false);
            assert_eq!(slot_corner(row, edge, true, false, scale), corner_rect(row, DockEdge::Bottom, icon, 16.0, scale), "{edge:?}");
            assert_ne!(slot_corner(row, edge, true, false, scale), slot_corner(row, edge, false, false, scale), "{edge:?}");
        }
        assert_eq!(slot_lane(row, DockEdge::Left, true, false, scale), wide_lane(row, scale));
        let button = plate(DockEdge::Left, 40.0, 44.0);
        assert_eq!(slot_lane(button, DockEdge::Left, false, false, scale), button_lane(button, DockEdge::Left, false, scale));
        let labelled = plate(DockEdge::Bottom, 40.0, 168.0);
        assert_eq!(slot_lane(labelled, DockEdge::Bottom, false, true, scale).pixels, 152);
    }

    #[test]
    fn a_window_row_s_overlay_sits_12_before_its_end_and_centred_across_it() {
        let row = LogicalRect { left: 100.0, top: 4.0, right: 340.0, bottom: 36.0 };
        let corner = row_end_overlay(row, DpiScale::from_dots_per_inch(96));
        assert_eq!((corner.left, corner.top, corner.right, corner.bottom), (316.0, 14.0, 328.0, 26.0));
        for dpi in [120, 144, 168] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let corner = row_end_overlay(row, scale);
            assert!((corner.right - 328.0).abs() <= scale.device_pixel() / 2.0 && corner.width() == 12.0, "{dpi}");
            let pixels = corner.left / scale.device_pixel();
            assert!((pixels - pixels.round()).abs() < 0.001, "{dpi}: on the grid");
        }
    }

    #[test]
    fn the_overflow_disc_sits_4_in_from_the_far_side_end_corner_clear_of_the_pip() {
        let scale = DpiScale::from_dots_per_inch(96);
        let disc = |edge: DockEdge| local(overflow_disc(plate(edge, 40.0, 40.0), edge, scale));
        assert_eq!(disc(DockEdge::Bottom), (30.0, 4.0, 36.0, 10.0), "top-right");
        assert_eq!(disc(DockEdge::Top), (30.0, 30.0, 36.0, 36.0), "bottom-right");
        assert_eq!(disc(DockEdge::Left), (30.0, 30.0, 36.0, 36.0), "bottom-right");
        assert_eq!(disc(DockEdge::Right), (4.0, 30.0, 10.0, 36.0), "bottom-left");
        for edge in EDGES {
            for cross in [48.0, 40.0, 32.0] {
                let plate = plate(edge, cross, cross);
                let disc = overflow_disc(plate, edge, scale);
                assert!(inside(disc, plate) && !overlaps(disc, pip_rect(plate, edge)), "{edge:?} {cross}");
            }
        }
    }

    #[test]
    fn an_overlay_draws_only_while_overlays_show() {
        let overlay = OverlayShown { epoch: 1, sequence: 2, previous: None };
        let badge = SlotBadge { overlay: Some(overlay), progress: None, call: None };
        assert_eq!(BadgeLook::default().overlay_of(badge), Some(overlay));
        assert_eq!(BadgeLook { overlays: false, ..BadgeLook::default() }.overlay_of(badge), None);
        assert_eq!(BadgeLook::default().overlay_of(SlotBadge::default()), None);
        assert!(BadgeLook::default().still && BadgeLook::default().overlays, "still until the bar says it moves");
    }

    #[test]
    fn an_overlay_s_key_is_its_own_and_follows_its_size() {
        assert_ne!(overlay_picture_key(1, 5, 16), overlay_picture_key(1, 5, 20));
        assert_ne!(overlay_picture_key(1, 5, 16), overlay_picture_key(1, 6, 16));
        assert_ne!(overlay_picture_key(1, 5, 16), tray_picture_key(5, 16, 0));
        assert_ne!(overlay_picture_key(1, 5, 16), overlay_picture_key(2, 5, 16), "a later take's first picture is its own");
        assert_eq!((overlay_side(40.0), overlay_side(48.0), overlay_side(32.0)), (16.0, 16.0, 12.0));
    }
}
