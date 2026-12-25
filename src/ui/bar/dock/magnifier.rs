//! The dock's growth under the pointer, as its bar keeps it: where the
//! pointer is along the row, how far in the growth is, and the row as the last
//! frame drew it. The bar's own layout stays the one at rest; what draws and
//! what answers the pointer read `shown`. A press holds the row as it was
//! drawn until its release, so a click lands on the icon that was under it.
//! At rest `shown` is that same layout and no frame is asked for. What the
//! pointer does to it is in `magnifier_pointer`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::magnify::{Ease, GROWN, Lens, Row};
use super::marks::{call_shown, slot_call};
use super::metrics::{BACK_REACH, back_plate_rect, tile_rect};
use crate::config::DockEdge;
use crate::render::LogicalRect;
use crate::ui::bar::Bar;
use crate::ui::bar::hives::tab_rect;
use crate::ui::bar::layout::{BarLayout, PlacedElement};
use crate::ui::bar::spec::ModuleKind;
use crate::ui::bar::window_list::{OVERFLOW_KEY, pip_rect};

/// The least time between two frames the pointer's moves alone ask for: past
/// the fastest screens, and far under a mouse's own rate.
const FRAME: Duration = Duration::from_millis(6);
/// The wait before the next frame of the growth itself, and before the pointer
/// is looked for again while it is between two icons.
const NEXT_FRAME: Duration = Duration::from_millis(10);
const NEXT_LOOK: Duration = Duration::from_millis(40);
/// Under how much growth an icon keeps the plate that says the pointer is on
/// it: a quarter of its size at rest.
const PLAIN_GROWTH: f32 = 0.25;
/// How far off an icon what it opens over itself is measured from, short of
/// the room its plate keeps.
const CLEAR: f32 = 2.0;

/// Whether the dock's icons grow under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Magnify {
    /// Never: the setting, the motion or a contrast theme says so.
    #[default]
    Off,
    /// Not while something opened from the bar is up.
    Held,
    On,
}

/// The growth of one dock.
#[derive(Debug, Default)]
pub(in crate::ui::bar) struct Magnifier {
    pub(super) mode: Magnify,
    /// Where along the row the pointer last was over the dock.
    pub(super) at: f32,
    pub(super) over: bool,
    /// It is between two icons above the plate, where the window is cut away
    /// and says nothing of it.
    pub(super) between: bool,
    pub(super) ease: Ease,
    /// A press holds the row as it is drawn.
    pub(super) pressed: bool,
    /// The most the icon under the pointer grows there.
    most: f32,
    /// What the last frame drew through: where, and how far in; none at rest.
    pub(super) drawn: Option<(f32, f32)>,
    shown: Option<BarLayout>,
    /// When the last frame was over, and how long it took.
    framed: Option<(Instant, Duration)>,
}

impl Magnifier {
    /// Forget the row, whose look or size is gone; what the bar was told
    /// stays.
    pub(in crate::ui::bar) fn forget(&mut self) {
        *self = Magnifier { mode: self.mode, ..Magnifier::default() };
    }

    /// Whether the last frame drew the row grown, or its plate on its way.
    pub(in crate::ui::bar) fn is_grown(&self) -> bool {
        self.shown.is_some()
    }
}

impl Bar {
    /// Take whether the dock's icons may grow. Returns whether that changes
    /// anything on this bar.
    pub fn set_magnify(&mut self, mode: Magnify) -> bool {
        self.spec.is_dock() && std::mem::replace(&mut self.magnifier.mode, mode) != mode
    }

    /// The size the icons are asked for beside their own, when they grow.
    pub(super) fn grown_side(&self) -> Option<f32> {
        (self.spec.is_dock() && self.magnifier.mode != Magnify::Off).then_some(GROWN)
    }

    /// The layout as the last frame drew it: the row's at rest, or grown, or
    /// with its plate between its two forms.
    pub(in crate::ui::bar) fn shown(&self) -> &BarLayout {
        self.magnifier.shown.as_ref().unwrap_or(&self.layout)
    }

    /// Whether the row grows, or stays grown, under the pointer: never while
    /// a button is dragged or the row glides to its places.
    pub(in crate::ui::bar) fn grows(&self) -> bool {
        self.magnifier.mode == Magnify::On && self.magnifier.over && !self.drag.lifted && !self.glides()
    }

    /// Whether the growth alone says which icon the pointer is on: not where a
    /// full row leaves it too little.
    pub(in crate::ui::bar) fn growth_shows(&self) -> bool {
        self.grows() && self.magnifier.most >= PLAIN_GROWTH
    }

    // ====================================================
    //  The frame
    // ====================================================

    /// `layout` as a frame at `now` on a bar `length` long shows it, `None` at
    /// rest. The bar keeps it with `keep_shown` once drawn.
    pub(in crate::ui::bar) fn grown_layout(&mut self, layout: &BarLayout, length: f32, now: Instant) -> Option<BarLayout> {
        let row = Row::of(layout, length);
        if row.is_none() {
            // The last icon went from under the pointer.
            self.magnifier.forget();
        }
        let grows = self.grows();
        let magnifier = &mut self.magnifier;
        let Some(row) = row.filter(|_| magnifier.mode != Magnify::Off) else {
            magnifier.ease = Ease::default();
            magnifier.drawn = None;
            return None;
        };
        if !magnifier.pressed {
            magnifier.ease.head(grows, now);
            let progress = magnifier.ease.progress(now);
            magnifier.drawn = (progress > 0.0).then_some((magnifier.at, progress));
        }
        magnifier.most = row.most_growth(magnifier.at.clamp(row.plate.left, row.plate.right));
        magnifier.drawn.map(|(at, progress)| Lens::over(at, row, progress).show(layout))
    }

    pub(in crate::ui::bar) fn keep_shown(&mut self, shown: Option<BarLayout>) {
        self.magnifier.shown = shown;
    }

    /// Whether the growth has further to go than the last frame showed it.
    pub fn magnify_runs(&self) -> bool {
        let shown = self.magnifier.drawn.map_or(0.0, |(_, progress)| progress);
        self.magnifier.mode != Magnify::Off && !self.magnifier.pressed && shown != if self.grows() { 1.0 } else { 0.0 }
    }

    /// Whether the dock would show otherwise than the last frame drew it: the
    /// growth or the spread runs, or the pointer went along a grown row.
    pub fn magnify_lags(&self) -> bool {
        let moved = self.magnifier.drawn.is_some_and(|(at, _)| at != self.magnifier.at);
        self.magnify_runs() || self.spread_runs() || (moved && !self.magnifier.pressed && self.magnifier.mode != Magnify::Off)
    }

    /// A frame begun at `begun` was over at `now`.
    pub fn magnify_framed(&mut self, begun: Instant, now: Instant) {
        self.magnifier.framed = Some((now, now.saturating_duration_since(begun)));
    }

    /// Whether the last frame is old enough for the next. A slow one leaves as
    /// long as it took to the timers and the input that wait behind frames.
    pub fn magnify_due(&self, now: Instant) -> bool {
        self.magnifier.framed.is_none_or(|(over, took)| now.saturating_duration_since(over) >= FRAME.max(took))
    }

    /// When the last frame was over and how long it took.
    pub fn last_frame(&self) -> Option<(Instant, Duration)> {
        self.magnifier.framed
    }

    /// How long until the row has to be seen to again: soon while it shows
    /// otherwise than it was drawn, later while the pointer is between two icons, and never
    /// at rest or grown under a pointer on it.
    pub fn magnify_wait(&self) -> Option<Duration> {
        if self.magnify_lags() { Some(NEXT_FRAME) } else { self.magnifier.between.then_some(NEXT_LOOK) }
    }

    // ====================================================
    //  What rises off the plate
    // ====================================================

    /// The parts of `element`'s icon that stand above the plate of `layout`:
    /// its tile, the tab of a hive one of its windows is in, the mark of a
    /// watched one, and the ring of one that calls over glass.
    pub(in crate::ui::bar) fn risen(&self, layout: &BarLayout, element: &PlacedElement) -> impl Iterator<Item = LogicalRect> + use<> {
        let plate = layout.dock_plate();
        let tile = plate.map(|(_, step)| tile_rect(element.visual, step));
        let slot = self.window_list.slot(element.path.item).filter(|_| element.kind == ModuleKind::WindowList);
        let tab = tile.filter(|_| slot.is_some_and(|slot| slot.hive_tab.is_some())).map(|tile| tab_rect(around(tile), DockEdge::Bottom));
        let mark = tile.filter(|_| slot.is_some_and(|slot| slot.watched)).map(|tile| pip_rect(around(tile), DockEdge::Bottom));
        let ring = plate.filter(|_| self.has_ring(element)).map(|(_, step)| back_plate_rect(element.visual, step));
        let top = plate.map_or(f32::MAX, |(plate, _)| plate.top);
        [tile, tab, mark, ring].into_iter().flatten().filter(move |part| part.top < top)
    }

    /// Whether a ring stands behind `element`'s icon: over glass, while its app
    /// calls, or one the "+N" tile holds.
    fn has_ring(&self, element: &PlacedElement) -> bool {
        let Some(glass) = self.glass.as_deref().filter(|_| element.kind == ModuleKind::WindowList) else {
            return false;
        };
        let look = self.look(&glass.dock);
        if element.path.item != OVERFLOW_KEY {
            return self.window_list.slot(element.path.item).is_some_and(|slot| slot_call(slot, &look).is_some());
        }
        let held = self.overflow_slots();
        let mut slots = held.iter().filter_map(|key| self.window_list.slot(*key));
        slots.any(|slot| call_shown(slot.attention, slot.badge.call.map(|call| call.kind), &look).is_some())
    }

    /// The parts of every shown icon above `line`, for the window's region.
    pub(in crate::ui::bar) fn risen_above(&self, line: f32) -> Vec<LogicalRect> {
        let Some(shown) = &self.magnifier.shown else {
            return Vec::new();
        };
        let shown_elements = shown.elements.iter().filter(|element| !self.drag_hides(element.path.item));
        shown_elements.flat_map(|element| self.risen(shown, element)).filter(|part| part.top < line).collect()
    }

    /// Where what opens over `element` as it shows stands: its column of the
    /// plate, up to its icon's top once that rises past it.
    pub(in crate::ui::bar) fn stood_on(&self, element: &PlacedElement) -> LogicalRect {
        let Some((plate, step)) = self.shown().dock_plate() else {
            return element.visual;
        };
        let top = plate.top.min(tile_rect(element.visual, step).top - CLEAR);
        LogicalRect { top, ..element.visual }
    }

    /// The window buttons as the last frame drew them.
    pub(in crate::ui::bar) fn shown_window_elements(&self) -> impl Iterator<Item = &PlacedElement> {
        self.shown().elements.iter().filter(|element| element.kind == ModuleKind::WindowList)
    }

    /// The shown button of the slot `key`, or the overflow tile holding it.
    pub(in crate::ui::bar) fn button_of(layout: &BarLayout, key: u64) -> Option<&PlacedElement> {
        let button = |item: u64| layout.elements.iter().find(move |element| element.kind == ModuleKind::WindowList && element.path.item == item);
        button(key).or_else(|| button(OVERFLOW_KEY))
    }
}

/// What a mark at an icon's corner is placed in: the `tile` with the room its
/// back plate has round it at rest.
pub(super) fn around(tile: LogicalRect) -> LogicalRect {
    LogicalRect { left: tile.left - BACK_REACH, top: tile.top - BACK_REACH, right: tile.right + BACK_REACH, bottom: tile.bottom + BACK_REACH }
}
