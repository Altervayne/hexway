//! The dock spread out: a bar from side to side of the screen, flat on its
//! edge, under a window that stands on the strip kept for it. Only the plate
//! grows; the icons keep their size and their columns and sink by the gap the
//! plate stood off the edge. The layout the bar keeps is the one it is on its
//! way to, floating or spread, so what opens from it opens where it will stand;
//! what a frame shows of the way there lies over it, as the growth does.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::magnify::Ease;
use super::metrics::{EDGE_GAP, IconStep};
use crate::render::LogicalSize;
use crate::ui::bar::Bar;
use crate::ui::bar::layout::{BarLayout, Container, ContainerKind};

/// How long the plate takes from one form to the other.
const SPREADING: Duration = Duration::from_millis(200);
/// How far the spread plate reaches past the screen's sides and foot, where
/// its border goes out of sight.
const PAST: f32 = 1.0;

/// How far one dock has spread.
#[derive(Debug)]
pub(in crate::ui::bar) struct Spread {
    /// The form it is in, or on its way to.
    pub(super) wide: bool,
    pub(super) ease: Ease,
    /// How spread the last frame drew it.
    drawn: f32,
}

impl Default for Spread {
    fn default() -> Spread {
        Spread { wide: false, ease: Ease::standing(0.0).taking(SPREADING), drawn: 0.0 }
    }
}

impl Spread {
    fn goal(&self) -> f32 {
        if self.wide { 1.0 } else { 0.0 }
    }
}

impl Bar {
    /// Send the dock to its spread form or back from where it is, or have it
    /// there at once when nothing `travels`. Returns whether that is new.
    pub fn set_spread(&mut self, wide: bool, travels: bool) -> bool {
        self.set_spread_at(wide, travels, Instant::now())
    }

    pub(super) fn set_spread_at(&mut self, wide: bool, travels: bool, now: Instant) -> bool {
        if !self.spec.is_dock() || self.spread.wide == wide {
            return false;
        }
        self.spread.wide = wide;
        if travels {
            self.spread.ease.head(wide, now);
        } else {
            self.spread.ease = Ease::standing(self.spread.goal()).taking(SPREADING);
        }
        // The plate's new ends are no landing of its row.
        self.land_group();
        true
    }

    /// Whether the dock is spread, or on its way there.
    pub fn is_spread(&self) -> bool {
        self.spread.wide
    }

    /// Whether the plate has further to go than the last frame showed it.
    pub fn spread_runs(&self) -> bool {
        self.spec.is_dock() && self.spread.drawn != self.spread.goal()
    }

    /// `floating`, a dock's layout, as the bar keeps it in the form it is in or
    /// on its way to, and the floating one beside it when that is another.
    pub(in crate::ui::bar) fn settled(&self, floating: BarLayout, size: LogicalSize) -> (BarLayout, Option<BarLayout>) {
        if !(self.spec.is_dock() && self.spread.wide) {
            return (floating, None);
        }
        (self.spread_by(&floating, 1.0, size), Some(floating))
    }

    /// What a frame at `now` on a bar of `size` shows of the `floating` layout,
    /// grown under the pointer and spread as far as it has come; `None` where
    /// that is the layout the bar keeps.
    pub(in crate::ui::bar) fn shown_layout(&mut self, floating: &BarLayout, size: LogicalSize, now: Instant) -> Option<BarLayout> {
        let grown = self.grown_layout(floating, size.width, now);
        if !self.spec.is_dock() {
            return grown;
        }
        let run = self.spread.ease.progress(now);
        let share = run * run * (3.0 - 2.0 * run);
        self.spread.drawn = share;
        if grown.is_none() && share == self.spread.goal() {
            return None;
        }
        Some(self.spread_by(grown.as_ref().unwrap_or(floating), share, size))
    }

    /// `floating`, a dock's layout on a bar of `size`, `share` of the way to
    /// its spread form.
    fn spread_by(&self, floating: &BarLayout, share: f32, size: LogicalSize) -> BarLayout {
        let Some((plate, step)) = floating.dock_plate().filter(|_| share > 0.0) else {
            return floating.clone();
        };
        let toward = |from: f32, to: f32| from + (to - from) * share;
        // The strip's own top: the window over it ends there to the pixel.
        let top = toward(plate.top, self.spec.overhang());
        // An icon short of the largest stands in the middle of the bar.
        let sink = share * (EDGE_GAP - (IconStep::Large.icon() - step.icon()) / 2.0);
        let mut spread = floating.clone();
        for container in &mut spread.containers {
            if let Container { kind: ContainerKind::DockPlate(dock), bounds } = container {
                dock.wide = share;
                bounds.left = toward(plate.left, -PAST);
                bounds.right = toward(plate.right, size.width + PAST);
                bounds.top = top;
                bounds.bottom = toward(plate.bottom, size.height + PAST);
            }
        }
        for line in &mut spread.separators {
            line.center.y += sink;
        }
        for element in &mut spread.elements {
            element.visual.top = top.min(element.visual.top + sink);
            element.visual.bottom += sink;
            if let Some(hit) = &mut element.hit {
                hit.top = top;
            }
        }
        spread
    }
}
