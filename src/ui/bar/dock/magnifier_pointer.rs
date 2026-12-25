//! What the pointer does to the dock's growth: the icon it is on in the row as
//! it grows there, a press that holds the row as it was drawn, a release and a
//! leave. Between two risen icons the window is cut away, so a click there
//! reaches what is behind and the window is told the pointer left; the row
//! stays as it is all the same while the pointer is under the line from one
//! icon's top to the next, and its place is looked up until it is not.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::magnifier::Magnify;
use super::magnify::{Ease, Lens, Row};
use super::metrics::tile_rect;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::bar::layout::{BarLayout, PlacedElement, WidgetPath};
use crate::ui::bar::pointer::{InputOutcome, PointerEvent};
use crate::ui::bar::{Bar, WindowButtonHit};

/// Where the pointer is, whether the bar's window is what is under it there, and
/// whether it is what shows at the icon nearest to it (`Bar::icon_beside`).
#[derive(Clone, Copy, Debug)]
pub struct PointerPlace {
    pub at: LogicalPoint,
    pub on_bar: bool,
    pub icon_shows: bool,
}

impl Bar {
    /// The row as it grows under a pointer at `along`, while it may.
    fn grown_at(&self, along: f32, now: Instant) -> Option<BarLayout> {
        let row = Row::of(&self.layout, self.bar_size.width).filter(|_| self.magnifier.mode != Magnify::Off)?;
        Some(Lens::over(along, row, self.magnifier.ease.progress(now)).show(&self.layout))
    }

    /// The pointer went to `position`: the element it is on, in the row as it
    /// grows there. What is under the pointer stays under it, so the frame to
    /// come shows that same element there.
    pub(in crate::ui::bar) fn hover_at(&mut self, position: LogicalPoint, now: Instant) -> Option<WidgetPath> {
        self.magnifier.between = false;
        let Some(grown) = self.grown_at(position.x, now).filter(|_| !self.magnifier.pressed) else {
            return self.hit_test(position);
        };
        let hovered = self.hit_in(&grown, position);
        // Beside the row a spread plate is bare.
        let on_plate = Row::of(&self.layout, self.bar_size.width).is_some_and(|row| {
            position.x >= row.plate.left && position.x < row.plate.right && position.y >= row.plate.top
        });
        self.magnifier.over = hovered.is_some() || on_plate || self.between_icons(&grown, position);
        if self.magnifier.over {
            self.magnifier.at = position.x;
        }
        hovered
    }

    /// Whether `position` is above the plate of `grown` between two icons, no
    /// higher than the taller of them.
    fn between_icons(&self, grown: &BarLayout, position: LogicalPoint) -> bool {
        let Some((plate, step)) = grown.dock_plate() else {
            return false;
        };
        let tiles = || grown.elements.iter().map(|element| tile_rect(element.visual, step));
        let before = tiles().filter(|tile| tile.right <= position.x).max_by(|one, other| one.right.total_cmp(&other.right));
        let after = tiles().filter(|tile| tile.left > position.x).min_by(|one, other| one.left.total_cmp(&other.left));
        let (Some(before), Some(after)) = (before, after) else {
            return false;
        };
        position.y < plate.top && position.y >= before.top.min(after.top) && self.hit_in(grown, position).is_none()
    }

    /// The middle of the drawn icon nearest to `at` along the row.
    pub fn icon_beside(&self, at: LogicalPoint) -> Option<LogicalPoint> {
        let (_, step) = self.shown().dock_plate()?;
        let middles = self.shown().elements.iter().map(|element| {
            let tile = tile_rect(element.visual, step);
            LogicalPoint { x: (tile.left + tile.right) / 2.0, y: (tile.top + tile.bottom) / 2.0 }
        });
        middles.min_by(|one, other| (one.x - at.x).abs().total_cmp(&(other.x - at.x).abs()))
    }

    /// The pointer left the bar: nothing is held.
    pub(in crate::ui::bar) fn magnify_left(&mut self) {
        self.hold_magnify(false);
        self.magnifier.over = false;
        self.magnifier.between = false;
    }

    /// The bar was told the pointer left, or with `released` that the capture
    /// went, which it does after every release; `now` is where the pointer is,
    /// when that is known. A grown row stays grown under a pointer released on
    /// it, and under one that is only between two of its icons.
    pub fn on_leave(&mut self, now: Option<PointerPlace>, released: bool) -> InputOutcome {
        let kept = self.magnifier.over && !self.magnifier.pressed;
        let mut outcome = self.on_mouse(PointerEvent::Exited);
        if let Some(now) = now.filter(|_| kept) {
            if released && now.on_bar {
                self.hover_at(now.at, Instant::now());
            } else {
                self.keep_under(now);
            }
            outcome.magnified = self.magnify_lags();
        }
        outcome
    }

    /// The pointer was between two icons and is now at `now`. Once it moves on
    /// an icon the bar hears of it by itself, and this is over.
    pub fn look_between(&mut self, now: Option<PointerPlace>) {
        if std::mem::take(&mut self.magnifier.between) {
            self.magnifier.over = false;
            if let Some(now) = now {
                self.keep_under(now);
            }
        }
    }

    /// Keep the row grown under a pointer that is on the bar, or above the plate
    /// where the window is cut away between two icons and nothing covers them;
    /// its place there is to be looked up again. The next frame may well draw an
    /// icon there, since the row grows around the pointer.
    fn keep_under(&mut self, now: PointerPlace) {
        self.hover_at(now.at, Instant::now());
        let above = self.layout.dock_plate().is_some_and(|(plate, _)| now.at.y < plate.top);
        let between = above && now.icon_shows && !self.in_reach(now.at);
        self.magnifier.over = self.grows() && (now.on_bar || between);
        self.magnifier.between = self.magnifier.over && !now.on_bar;
    }

    /// Whether the window reaches to `position`, as it was last cut.
    fn in_reach(&self, position: LogicalPoint) -> bool {
        self.drawn_reach(Instant::now()).is_some_and(|reach| reach.iter().any(|part| part.contains(position)))
    }

    /// Hold the row as it is drawn, from a press to its release.
    pub(in crate::ui::bar) fn hold_magnify(&mut self, held: bool) {
        let magnifier = &mut self.magnifier;
        if !held && magnifier.pressed {
            magnifier.ease = Ease::standing(magnifier.drawn.map_or(0.0, |(_, progress)| progress));
        }
        magnifier.pressed = held && magnifier.mode != Magnify::Off;
    }

    /// A button other than the left went down at `position`, or came up there:
    /// the window button it is on. The release finds the row as the press did.
    pub fn on_other_button(&mut self, position: LogicalPoint, pressed: bool) -> Option<WindowButtonHit> {
        let hit = self.window_button_at(position);
        self.hold_magnify(pressed);
        hit
    }

    /// The element of `layout` under `position`: the one whose hit area holds
    /// it, or on the dock whose icon does, above the plate. The half-open
    /// `contains` keeps a shared boundary unambiguous.
    pub(in crate::ui::bar) fn hit_in(&self, layout: &BarLayout, position: LogicalPoint) -> Option<WidgetPath> {
        let holds = |rect: LogicalRect| rect.contains(position);
        let under = |element: &&PlacedElement| element.hit.is_some_and(holds) || self.risen(layout, element).any(holds);
        layout.elements.iter().find(under).map(|element| element.path)
    }
}
