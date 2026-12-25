//! The window list on the bar: the slots the application hands it (one per
//! app, or per window), each drawn as a button in the run the fixed modules
//! leave between the Start zone and the End zone. The list never moves a fixed
//! module: it fits its run, shrinking labels, then dropping to icons, then
//! folding the last slots into an overflow tile. While the pointer is over the
//! list nothing reflows: a closed window's button stays as an inert
//! placeholder and a new one waits until the pointer leaves. On a Wide bar an
//! app's row may open onto a row per window and a "New window" row. Each
//! button and row carries its app's badges: an overlay icon and progress.

// Submodules.
mod badge_draw;
mod badges;
mod button;
mod call_plates;
mod fit;
mod freeze;
mod icon_box;
mod marks;
mod member_row;
mod paint_order;
mod placement;
mod progress_lane;
mod room;
mod slot_badges;
mod tree;

// -- Crate Imports --
use crate::config::WindowButtons;
use crate::ui::bar::hives::HiveFace;
use crate::ui::ModuleLogo;
use crate::ui::start::{IconOf, TileGlyph};

pub use badges::{BadgeLook, OverlayShown, SlotBadge, overlay_picture_key};
pub(in crate::ui) use badge_draw::{LaneLook, draw_lane, draw_overlay, overlay_opacity};
pub(in crate::ui) use badges::{LaneTrack, button_lane, corner_rect, member_lane, overflow_disc, wide_lane};
pub(super) use button::{ButtonContent, draw_window_button, slot_call};
pub use call_plates::{CallKind, CallShown};
pub(in crate::ui) use call_plates::{CallPlate, call_fill, call_plate, draw_call_plate, worst_call};
pub(super) use fit::{Fit, FitMode};
pub(in crate::ui) use fit::LABEL_NARROWEST;
pub(super) use freeze::WindowListState;
pub(super) use icon_box::draw_stand_in;
pub(super) use marks::{
    LANE_INSET, active_line_rect, device_length, icon_rect, lane_rect, main_center, pip_rect, segment_rects,
};
#[cfg(test)]
pub(super) use marks::slot_icon_rect;
pub(super) use placement::{LaidList, WindowListInput, lay_window_list};
pub use progress_lane::{LaneState, ProgressShown, progress_percent};
pub(in crate::ui) use progress_lane::lane_matches;
pub(super) use room::{list_floor, list_padding, whole_list_run};

/// The key of the overflow tile, which no slot ever has.
pub(super) const OVERFLOW_KEY: u64 = u64::MAX;

// ########
// # Slot #
// ########

/// One button's worth, as the application describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSlot {
    /// Stable for as long as the slot lives: hover, press and every layer
    /// follow it, never its position.
    pub key: u64,
    /// The app's icon, drawn one pixel to one pixel once the device holds it.
    pub icon: Option<IconOf>,
    /// What shows until the icon arrives.
    pub initial: char,
    /// The title a labelled button and a row show.
    pub label: String,
    /// How many windows the slot holds; zero for a pinned app not running.
    pub windows: usize,
    /// It holds the active window.
    pub active: bool,
    /// It holds the window in front, whatever surface of Hexway's is over it.
    pub front: bool,
    /// It stands for an app kept on the bar, running or not.
    pub pinned: bool,
    /// A window of it asked for attention.
    pub attention: bool,
    /// Its window is watched.
    pub watched: bool,
    /// Its window is not responding.
    pub hung: bool,
    /// A launch from it is in flight.
    pub starting: bool,
    /// The rows under it on a Wide bar, when its windows show: one per
    /// window, then "New window".
    pub children: Vec<WindowChild>,
    /// What a hive's button shows; `None` for an app or a window.
    pub hive: Option<HiveFace>,
    /// The colour of a hive one of its windows belongs to: its button wears
    /// that hive's tab.
    pub hive_tab: Option<String>,
    /// One of Hexway's own windows: its button draws a logo, never the
    /// program's icon resource.
    pub own: bool,
    /// The module logo an own window's button draws; `None` is Hexway's.
    pub own_logo: Option<ModuleLogo>,
    /// The glyph or letters the person chose for its app, in place of its
    /// icon.
    pub face: Option<SlotFace>,
    /// Its app's overlay icon and progress: the newest overlay and the worst
    /// progress of its windows.
    pub badge: SlotBadge,
}

/// A glyph or letters standing for an app on its button.
#[derive(Clone, Copy, Debug)]
pub struct SlotFace(pub TileGlyph);

// Glyphs are statics: two faces show the same glyph when it is the same one.
impl PartialEq for SlotFace {
    fn eq(&self, other: &SlotFace) -> bool {
        match (self.0, other.0) {
            (TileGlyph::Glyph(one), TileGlyph::Glyph(two)) => std::ptr::eq(one, two),
            (one, two) => one == two,
        }
    }
}

impl Eq for SlotFace {}

/// A row under an app's or a hive's row on a Wide bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChild {
    /// Stable while the row lives, and never a slot's key.
    pub key: u64,
    /// The window it stands for, by its handle bits; `None` for "New window"
    /// or a closed member.
    pub window: Option<isize>,
    pub title: String,
    pub active: bool,
    /// What a hive member's row shows besides its title.
    pub member: Option<MemberRow>,
    /// Its window's overlay icon and progress.
    pub badge: SlotBadge,
    /// Its window stopped responding: its overlay is half seen.
    pub hung: bool,
}

/// A hive member's row: its icon and its hive's colour, the rail down the
/// group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberRow {
    pub icon: Option<IconOf>,
    pub initial: char,
    pub color: Option<String>,
}

/// Everything the bar shows of the window list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowListView {
    pub slots: Vec<WindowSlot>,
    pub buttons: Option<WindowButtons>,
}

impl WindowListView {
    /// How buttons show on a bar of this kind: a vertical bar never shows
    /// labels.
    pub(super) fn fit_mode(&self, horizontal: bool) -> FitMode {
        match (self.buttons, horizontal) {
            (_, false) | (None | Some(WindowButtons::Icons), true) => FitMode::Icons,
            (Some(WindowButtons::Labels), true) => FitMode::Labels,
            (Some(WindowButtons::Adaptive), true) => FitMode::Adaptive,
        }
    }
}
