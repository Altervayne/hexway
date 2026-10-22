//! A running app's badges on its Start tile: progress in the lane where the
//! running pill sits, the overlay icon at the icon's corner beside the lane,
//! and the plate of the call its windows make, glowing from the half the lane
//! runs in. A tile matches its windows as its running marks do. The
//! application hands over each running target's badges as a window list
//! surface shows them: grouped as the bar groups them, a call's plate still,
//! and the overlay already left out while Focus or Windows' own switch hide
//! it. A new set repaints the page only when a tile it draws shows
//! differently at Start's scale, and the clock's tick only while a lane of
//! unknown length shows and moves.

// -- Std Imports --
use std::cell::Cell;

// -- Crate Imports --
use super::Start;
use crate::config::{DockEdge, StartItem, StartTile, TileSize, TileTarget};
use crate::render::{DpiScale, LogicalRect, MotionScale};
use crate::ui::bar::{LaneState, LaneTrack, SlotBadge, corner_rect, lane_matches};

/// The lane's thickness, as on the bar.
const LANE_THICKNESS: f32 = 3.0;
/// How far a bar's lane sits in from its plate's edge: the corner keeps the
/// bar's clearance from a tile's lane by taking the plate to end there.
const LANE_INSET: f32 = 2.0;
/// The overlay's side on every tile.
const OVERLAY_SIDE: f32 = 16.0;

/// The badges of the running targets, and what they draw with.
#[derive(Default)]
pub(super) struct TileBadges {
    shown: Vec<(TileTarget, SlotBadge)>,
    /// Quiet mode, Focus or presenting: unknown lengths stand still.
    calm: bool,
    /// The second's place an unknown length steps to.
    pub(super) step: u8,
    /// The scale the tiles last drew at.
    pub(super) scale: Cell<Option<DpiScale>>,
}

/// Where the marks sit on each size: the pill's centre and top, in tile DIPs.
pub(super) fn mark_center(size: TileSize, width: f32) -> (f32, f32) {
    match size {
        TileSize::Small => (width / 2.0, 33.0),
        TileSize::Medium => (width / 2.0, 81.0),
        TileSize::Wide => (32.0, 52.0),
        TileSize::Large => (28.0, 44.0),
    }
}

/// The lane's length on each size, in DIPs.
fn lane_length(size: TileSize) -> f32 {
    match size {
        TileSize::Small => 24.0,
        TileSize::Medium => 48.0,
        TileSize::Wide | TileSize::Large => 40.0,
    }
}

/// The icon box a tile of each size draws: its place and side, in tile DIPs.
pub(super) fn face_box(size: TileSize) -> (f32, f32, f32) {
    match size {
        TileSize::Small => (8.0, 8.0, 24.0),
        TileSize::Medium => (28.0, 16.0, 32.0),
        TileSize::Wide => (16.0, 16.0, 32.0),
        TileSize::Large => (16.0, 16.0, 24.0),
    }
}

/// The lane of a tile of `size` in `bounds`: whole device pixels, centred
/// where its pill sits.
pub(super) fn tile_lane(size: TileSize, bounds: LogicalRect, scale: DpiScale) -> LaneTrack {
    let (center, top) = mark_center(size, bounds.width());
    let pixel = scale.device_pixel();
    let pixels = scale.logical_to_physical(lane_length(size)).max(1) as u32;
    let length = pixels as f32 * pixel;
    let thickness = scale.logical_to_physical(LANE_THICKNESS).max(1) as f32 * pixel;
    let (left, top) = (scale.snap(bounds.left + center - length / 2.0), scale.snap(bounds.top + top));
    LaneTrack { rect: LogicalRect { left, top, right: left + length, bottom: top + thickness }, pixels, horizontal: true }
}

/// The overlay of a tile of `size` in `bounds`: at its icon's bottom end
/// corner, 1 DIP clear of `lane` below it.
pub(super) fn tile_corner(size: TileSize, bounds: LogicalRect, lane: LaneTrack, scale: DpiScale) -> LogicalRect {
    let (x, y, side) = face_box(size);
    let icon = LogicalRect { left: bounds.left + x, top: bounds.top + y, right: bounds.left + x + side, bottom: bounds.top + y + side };
    let plate = LogicalRect { bottom: lane.rect.bottom + LANE_INSET, ..bounds };
    corner_rect(plate, DockEdge::Bottom, icon, OVERLAY_SIDE, scale)
}

/// The side a call's glow rises from on a tile of `size` in `bounds`: the
/// half its lane runs in.
pub(super) fn glow_side(size: TileSize, bounds: LogicalRect) -> DockEdge {
    let (_, top) = mark_center(size, bounds.width());
    if top * 2.0 < bounds.height() { DockEdge::Top } else { DockEdge::Bottom }
}

/// The badge `shown` holds for what `tile` opens.
fn badge_for(shown: &[(TileTarget, SlotBadge)], tile: &StartTile) -> SlotBadge {
    let Some(target) = &tile.target else {
        return SlotBadge::default();
    };
    shown.iter().find(|(held, _)| held == target).map_or_else(SlotBadge::default, |(_, badge)| *badge)
}

/// Whether `badge` shows a lane of unknown length.
fn shows_unknown(badge: SlotBadge) -> bool {
    badge.progress.is_some_and(|progress| progress.state == LaneState::Unknown)
}

/// Whether `fresh` draws as `old` on a tile of `size` at `scale`, unknown
/// lengths at `step` or `still`; with no scale yet, only equal badges do.
fn drawn_alike(fresh: SlotBadge, old: SlotBadge, size: TileSize, scale: Option<DpiScale>, step: u8, still: bool) -> bool {
    if fresh.overlay != old.overlay || fresh.call != old.call {
        return false;
    }
    match (fresh.progress, old.progress, scale) {
        (Some(fresh), Some(old), Some(scale)) => {
            let pixels = scale.logical_to_physical(lane_length(size)).max(1) as u32;
            lane_matches((fresh, old), pixels, scale, step, still)
        }
        (fresh, old, _) => fresh == old,
    }
}

impl Start {
    /// Each target a tile can show running, with the ids of its windows.
    pub fn running_targets(&self) -> Vec<(TileTarget, Vec<u64>)> {
        let mut targets: Vec<(TileTarget, Vec<u64>)> = Vec::new();
        for window in &self.windows {
            for target in &window.targets {
                match targets.iter_mut().find(|(held, _)| held == target) {
                    Some((_, windows)) => windows.push(window.id),
                    None => targets.push((target.clone(), vec![window.id])),
                }
            }
        }
        targets
    }

    /// The running targets' badges, and whether a calm stills unknown
    /// lengths: whether a tile shown draws differently.
    pub fn set_tile_badges(&mut self, badges: Vec<(TileTarget, SlotBadge)>, calm: bool) -> bool {
        let (was_still, still) = (self.tile_badges_still(), calm || self.motion.scale == MotionScale::Off);
        let (scale, step) = (self.tile_badges.scale.get(), self.tile_badges.step);
        let changed = self.tiles_in_view().iter().any(|tile| {
            let (fresh, old) = (badge_for(&badges, tile), badge_for(&self.tile_badges.shown, tile));
            !drawn_alike(fresh, old, tile.size, scale, step, still) || (was_still != still && shows_unknown(fresh))
        });
        self.tile_badges.shown = badges;
        self.tile_badges.calm = calm;
        if changed {
            self.repaint_tiles();
        }
        changed
    }

    /// The clock reached `second`: whether a lane of unknown length on a
    /// tile shown moves to another place.
    pub fn tile_badge_tick(&mut self, second: u8) -> bool {
        let step = second % 4;
        if std::mem::replace(&mut self.tile_badges.step, step) == step || self.tile_badges_still() {
            return false;
        }
        let moved = self.tiles_in_view().iter().any(|tile| shows_unknown(badge_for(&self.tile_badges.shown, tile)));
        if moved {
            self.repaint_tiles();
        }
        moved
    }

    /// The badge `tile` shows.
    pub(super) fn tile_badge(&self, tile: &StartTile) -> SlotBadge {
        badge_for(&self.tile_badges.shown, tile)
    }

    /// Whether unknown lengths stand still: in a calm, or with motion off.
    pub(super) fn tile_badges_still(&self) -> bool {
        self.tile_badges.calm || self.motion.scale == MotionScale::Off
    }

    /// The tiles in view: the current page's drawn tiles, the tiles of the
    /// tab each panel shows, and the open folder's.
    fn tiles_in_view(&self) -> Vec<&StartTile> {
        let folder = match self.open_folder_item() {
            Some(StartItem::Folder { tiles, .. }) => tiles.as_slice(),
            _ => &[],
        };
        let items = self.current_items();
        let page = self.drawn_tiles().into_iter().flat_map(|index| match items.get(index) {
            Some(StartItem::Tile(tile)) => vec![tile],
            Some(StartItem::Panel(_)) => self
                .inner_items(index)
                .0
                .iter()
                .filter_map(|item| match item {
                    StartItem::Tile(tile) => Some(tile),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        });
        page.chain(folder).collect()
    }

    /// The page, and the open folder's panel, draw again.
    fn repaint_tiles(&mut self) {
        self.motion.page_changed_in_place();
        if self.arrange.folder.is_some() {
            self.motion.overlay_changed(false);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{badge_for, drawn_alike, face_box, glow_side, mark_center, tile_corner, tile_lane};
    use crate::config::{DockEdge, StartItem, StartTile, TileSize, TileTarget};
    use crate::render::{DpiScale, LogicalRect, MotionScale};
    use crate::ui::bar::{CallKind, CallShown, LaneState, OverlayShown, ProgressShown, SlotBadge};
    use crate::ui::start::StartWindow;
    use crate::ui::start::start_tests::opened;

    const SIZES: [TileSize; 4] = [TileSize::Small, TileSize::Medium, TileSize::Wide, TileSize::Large];

    fn bounds(size: TileSize) -> LogicalRect {
        let (width, height) = match size {
            TileSize::Small => (40.0, 40.0),
            TileSize::Medium => (88.0, 88.0),
            TileSize::Wide => (184.0, 88.0),
            TileSize::Large => (184.0, 184.0),
        };
        LogicalRect { left: 100.0, top: 60.0, right: 100.0 + width, bottom: 60.0 + height }
    }

    fn local(rect: LogicalRect) -> (f32, f32, f32, f32) {
        (rect.left - 100.0, rect.top - 60.0, rect.right - 100.0, rect.bottom - 60.0)
    }

    fn tile(size: TileSize, target: &str) -> StartTile {
        StartTile {
            size,
            label: target.to_owned(),
            target: Some(TileTarget::App(target.to_owned())),
            locked: false,
            record: None,
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        }
    }

    fn window(id: u64, targets: &[&str]) -> StartWindow {
        StartWindow {
            id,
            title: String::new(),
            app_name: String::new(),
            app: 1,
            icon: None,
            initial: 'A',
            targets: targets.iter().map(|target| TileTarget::App((*target).to_owned())).collect(),
            launchable: true,
            active: false,
            attention: false,
        }
    }

    fn progress(state: LaneState, value: Option<u16>) -> SlotBadge {
        SlotBadge { progress: Some(ProgressShown { state, value }), ..SlotBadge::default() }
    }

    fn badges(target: &str, badge: SlotBadge) -> Vec<(TileTarget, SlotBadge)> {
        vec![(TileTarget::App(target.to_owned()), badge)]
    }

    #[test]
    fn each_lane_sits_where_the_running_pill_does_at_the_mockup_s_lengths() {
        let scale = DpiScale::from_dots_per_inch(96);
        let at = |size| {
            let lane = tile_lane(size, bounds(size), scale);
            (local(lane.rect), lane.pixels)
        };
        assert_eq!(at(TileSize::Small), ((8.0, 33.0, 32.0, 36.0), 24));
        assert_eq!(at(TileSize::Medium), ((20.0, 81.0, 68.0, 84.0), 48));
        assert_eq!(at(TileSize::Wide), ((12.0, 52.0, 52.0, 55.0), 40));
        assert_eq!(at(TileSize::Large), ((8.0, 44.0, 48.0, 47.0), 40));
        for size in SIZES {
            let (center, top) = mark_center(size, bounds(size).width());
            let lane = tile_lane(size, bounds(size), scale);
            assert_eq!(((lane.rect.left + lane.rect.right) / 2.0 - 100.0, lane.rect.top - 60.0), (center, top), "{size:?}");
            assert!(lane.horizontal);
        }
    }

    #[test]
    fn the_overlay_sits_at_the_icon_s_corner_where_the_mockup_measures_it() {
        let scale = DpiScale::from_dots_per_inch(96);
        let at = |size| local(tile_corner(size, bounds(size), tile_lane(size, bounds(size), scale), scale));
        assert_eq!(at(TileSize::Small), (20.0, 16.0, 36.0, 32.0));
        assert_eq!(at(TileSize::Medium), (48.0, 34.0, 64.0, 50.0));
        assert_eq!(at(TileSize::Wide), (36.0, 34.0, 52.0, 50.0));
        assert_eq!(at(TileSize::Large), (28.0, 26.0, 44.0, 42.0));
    }

    #[test]
    fn at_every_scale_the_lane_is_whole_pixels_and_the_overlay_clears_it_inside_the_tile() {
        for dpi in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            for size in SIZES {
                let tile = bounds(size);
                let lane = tile_lane(size, tile, scale);
                let corner = tile_corner(size, tile, lane, scale);
                let case = format!("{size:?} {dpi}");
                assert!((lane.rect.width() / scale.device_pixel() - lane.pixels as f32).abs() < 0.01, "{case}");
                assert!(lane.rect.top - corner.bottom >= 1.0 - 0.001, "{case}: 1 DIP clear of the lane");
                let inside = |rect: LogicalRect| rect.left >= tile.left && rect.right <= tile.right && rect.top >= tile.top && rect.bottom <= tile.bottom;
                assert!(inside(lane.rect) && inside(corner), "{case}");
                let (x, y, side) = face_box(size);
                assert!(corner.right > tile.left + x + side / 2.0 && corner.bottom > tile.top + y + side / 2.0, "{case}: on the icon's corner");
                for at in [corner.left, corner.top, lane.rect.left, lane.rect.top] {
                    let pixels = at / scale.device_pixel();
                    assert!((pixels - pixels.round()).abs() < 0.001, "{case}: {at} off the grid");
                }
            }
        }
    }

    #[test]
    fn a_call_glows_from_the_half_its_lane_runs_in() {
        assert_eq!(glow_side(TileSize::Small, bounds(TileSize::Small)), DockEdge::Bottom);
        assert_eq!(glow_side(TileSize::Medium, bounds(TileSize::Medium)), DockEdge::Bottom);
        assert_eq!(glow_side(TileSize::Wide, bounds(TileSize::Wide)), DockEdge::Bottom);
        assert_eq!(glow_side(TileSize::Large, bounds(TileSize::Large)), DockEdge::Top, "under the head");
    }

    #[test]
    fn a_tile_finds_the_badge_of_what_it_opens_and_none_without_a_target() {
        let shown = badges("files", progress(LaneState::Error, None));
        assert_eq!(badge_for(&shown, &tile(TileSize::Medium, "files")), shown[0].1);
        assert_eq!(badge_for(&shown, &tile(TileSize::Medium, "mail")), SlotBadge::default());
        let bare = StartTile { target: None, ..tile(TileSize::Medium, "files") };
        assert_eq!(badge_for(&shown, &bare), SlotBadge::default());
    }

    #[test]
    fn a_new_badge_draws_alike_only_when_its_lane_and_marks_are_the_same_pixels() {
        let normal = |value: u16| progress(LaneState::Normal, Some(value));
        let scale = Some(DpiScale::from_dots_per_inch(96));
        // On a 48 pixel lane 30000 and 30500 both fill 22 pixels; 32000 fills 23.
        assert!(drawn_alike(normal(30_000), normal(30_500), TileSize::Medium, scale, 0, false));
        assert!(!drawn_alike(normal(30_000), normal(32_000), TileSize::Medium, scale, 0, false));
        assert!(!drawn_alike(normal(30_000), normal(30_500), TileSize::Medium, None, 0, false), "no scale yet");
        assert!(!drawn_alike(normal(1), SlotBadge::default(), TileSize::Small, scale, 0, false));
        let error = |value| progress(LaneState::Error, value);
        assert!(drawn_alike(error(None), error(Some(9)), TileSize::Wide, scale, 0, false));
        let overlay = SlotBadge { overlay: Some(OverlayShown { epoch: 1, sequence: 2, previous: None }), ..error(None) };
        assert!(!drawn_alike(overlay, error(None), TileSize::Wide, scale, 0, false), "an overlay came");
        let call = SlotBadge { call: Some(CallShown { kind: CallKind::Error, breath: None }), ..error(None) };
        assert!(!drawn_alike(call, error(None), TileSize::Wide, scale, 0, false), "a plate came");
    }

    #[test]
    fn the_running_targets_name_each_target_s_windows_as_the_running_marks_match_them() {
        let mut start = opened(Vec::new());
        start.windows = vec![window(10, &["files", "explorer"]), window(11, &["files"]), window(12, &["mail"])];
        let targets = start.running_targets();
        let of = |name: &str| targets.iter().find(|(target, _)| *target == TileTarget::App(name.to_owned())).map(|(_, ids)| ids.clone());
        assert_eq!(targets.len(), 3);
        assert_eq!((of("files"), of("explorer"), of("mail")), (Some(vec![10, 11]), Some(vec![10]), Some(vec![12])));
    }

    #[test]
    fn new_badges_repaint_only_the_tiles_shown_and_only_when_they_draw_differently() {
        let mut start = opened(vec![StartItem::Tile(tile(TileSize::Medium, "files"))]);
        start.tile_badges.scale.set(Some(DpiScale::from_dots_per_inch(96)));
        start.motion.page_dirty = false;
        assert!(start.set_tile_badges(badges("files", progress(LaneState::Normal, Some(30_000))), false));
        assert!(start.motion.page_dirty, "the page draws again");
        start.motion.page_dirty = false;
        assert!(!start.set_tile_badges(badges("files", progress(LaneState::Normal, Some(30_500))), false), "the same pixels");
        assert!(start.set_tile_badges(badges("files", progress(LaneState::Normal, Some(32_000))), false));
        assert!(start.set_tile_badges(badges("mail", progress(LaneState::Error, None)), false), "the lane went");
        assert_eq!(start.tile_badge(&tile(TileSize::Medium, "files")), SlotBadge::default());
        start.motion.page_dirty = false;
        assert!(!start.set_tile_badges(badges("mail", progress(LaneState::Paused, None)), false), "no tile shows mail");
        assert!(!start.motion.page_dirty);
    }

    #[test]
    fn an_unknown_length_steps_on_the_tick_unless_a_calm_or_motion_off_stills_it() {
        let mut start = opened(vec![StartItem::Tile(tile(TileSize::Wide, "sync"))]);
        let unknown = badges("sync", progress(LaneState::Unknown, None));
        start.set_tile_badges(unknown.clone(), false);
        assert!(start.tile_badge_tick(1), "the segment steps");
        assert!(!start.tile_badge_tick(1), "the same second");
        assert!(start.tile_badge_tick(6), "6 is place 2");
        assert!(start.set_tile_badges(unknown.clone(), true), "a calm stills it where it stands");
        assert!(!start.tile_badge_tick(7), "the calm keeps it still");
        assert!(start.set_tile_badges(unknown.clone(), false), "the calm ended");
        start.motion.scale = MotionScale::Off;
        assert!(!start.tile_badge_tick(8), "motion off keeps it still");
        start.motion.scale = MotionScale::Full;
        start.set_tile_badges(badges("sync", progress(LaneState::Normal, Some(9))), false);
        assert!(!start.tile_badge_tick(9) && !start.tile_badge_tick(10), "a fill never ticks");
    }

    #[test]
    fn a_folder_s_tiles_count_only_while_its_panel_is_open() {
        let folder = StartItem::Folder {
            name: String::new(),
            size: TileSize::Medium.footprint(),
            tiles: vec![tile(TileSize::Medium, "files")],
            hidden: 0,
            record: "folder.a".to_owned(),
        };
        let mut start = opened(vec![folder]);
        start.tile_badges.scale.set(Some(DpiScale::from_dots_per_inch(96)));
        assert!(!start.set_tile_badges(badges("files", progress(LaneState::Error, None)), false), "closed: nothing drawn");
        start.open_folder(0);
        start.motion.overlay_dirty = false;
        assert!(start.set_tile_badges(badges("files", progress(LaneState::Paused, None)), false));
        assert!(start.motion.overlay_dirty, "the panel draws again");
    }
}
