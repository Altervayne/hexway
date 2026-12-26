//! The element the keyboard is on while a bar holds it: what the arrows move
//! between, what stays under them as the bar changes, and the ring drawn
//! round it. The focus names what an element is, not where it sits, so a
//! window that opens or closes beside it moves nothing; once the element
//! itself is gone, its neighbour has the focus.

// -- Std Imports --
use std::mem::discriminant;

// -- Crate Imports --
use super::Bar;
use super::dock::tile_rect;
use super::layout::{BarLayout, PlacedElement};
use super::spec::ModuleKind;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::ui::controls::draw_focus_ring;
use crate::ui::widgets::{MediaPart, chip_parts};

/// The ring's corners round an icon, of the icon's side, and round anything
/// on a strip.
const TILE_ROUNDING: f32 = 0.25;
const STRIP_RADIUS: f32 = 6.0;
/// What the ring takes round the bounds it is drawn for, and what it leaves
/// between itself and a strip's edges. On a strip it comes closer from the
/// sides, off the elements beside it.
const RING_REACH: f32 = 4.0;
const STRIP_INSET: f32 = 1.0;
const SIDE_INSET: f32 = 2.0;

/// Where a key moves the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMove {
    Previous,
    Next,
    First,
    Last,
}

/// The focused element: the module, a window button's or a tray icon's own
/// key, and its place in the row, for when it is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeyFocus {
    kind: ModuleKind,
    item: u64,
    place: usize,
}

/// Whether two elements are the same module, whatever their size or their
/// place in the row is now.
fn same_module(one: ModuleKind, other: ModuleKind) -> bool {
    match (one, other) {
        (ModuleKind::Chip(one, _), ModuleKind::Chip(other, _)) => one == other,
        (ModuleKind::Indicator(one), ModuleKind::Indicator(other)) => one == other,
        (ModuleKind::AppEntry(one, _), ModuleKind::AppEntry(other, _)) => one == other,
        _ => discriminant(&one) == discriminant(&other),
    }
}

/// The place the focus moves to from `at` among `count`, round at both ends.
fn moved(at: Option<usize>, count: usize, to: KeyMove) -> usize {
    match (to, at) {
        (KeyMove::First, _) | (KeyMove::Next, None) => 0,
        (KeyMove::Last, _) | (KeyMove::Previous, None) => count - 1,
        (KeyMove::Next, Some(at)) => (at + 1) % count,
        (KeyMove::Previous, Some(at)) => (at + count - 1) % count,
    }
}

impl Bar {
    /// The elements of `layout` a click does something on, from its start to
    /// its end.
    fn key_stops<'layout>(&self, layout: &'layout BarLayout) -> Vec<&'layout PlacedElement> {
        let answers = |element: &&PlacedElement| element.hit.is_some() && !self.window_list.is_placeholder(element.path.item);
        let mut stops: Vec<_> = layout.elements.iter().filter(answers).collect();
        stops.sort_by(|one, other| one.visual.left.total_cmp(&other.visual.left));
        stops
    }

    /// What tells `element` from the others of its module.
    fn key_item(&self, element: &PlacedElement) -> u64 {
        match element.kind {
            ModuleKind::TrayIcon(slot) => self.status.tray.borrow().on_bar.get(usize::from(slot)).map_or(0, |icon| icon.id),
            _ => element.path.item,
        }
    }

    /// Where the focus is among `stops`: on its element, or on the one now in
    /// its place.
    fn focused_place(&self, stops: &[&PlacedElement]) -> Option<usize> {
        let focus = self.key_focus?;
        let is_it = |element: &&PlacedElement| same_module(element.kind, focus.kind) && self.key_item(element) == focus.item;
        stops.iter().position(is_it).or_else(|| Some(focus.place.min(stops.len().checked_sub(1)?)))
    }

    /// The focused element of `layout`.
    fn key_focused<'layout>(&self, layout: &'layout BarLayout) -> Option<&'layout PlacedElement> {
        let stops = self.key_stops(layout);
        self.focused_place(&stops).map(|place| stops[place])
    }

    /// A frame was laid out: the focus notes where its element is in it, or
    /// goes to the one now in its place.
    pub(super) fn settle_key_focus(&mut self) {
        if self.key_focus.is_none() {
            return;
        }
        let stops = self.key_stops(&self.layout);
        if let Some(place) = self.focused_place(&stops) {
            self.key_focus = Some(KeyFocus { kind: stops[place].kind, item: self.key_item(stops[place]), place });
        }
    }

    /// Whether the keyboard has somewhere to go on the bar as last drawn; one
    /// not drawn yet may have.
    pub fn takes_key_focus(&self) -> bool {
        self.layout.elements.is_empty() || !self.key_stops(self.shown()).is_empty()
    }

    /// Move the focus, or put it on the bar. Returns whether it is on one now.
    pub fn move_key_focus(&mut self, to: KeyMove) -> bool {
        let stops = self.key_stops(self.shown());
        if stops.is_empty() {
            return false;
        }
        let place = moved(self.focused_place(&stops), stops.len(), to);
        let element = stops[place];
        self.key_focus = Some(KeyFocus { kind: element.kind, item: self.key_item(element), place });
        true
    }

    /// Take the focus off the bar. Returns whether it was on it.
    pub fn clear_key_focus(&mut self) -> bool {
        self.key_focus.take().is_some()
    }

    /// The id of the tray icon the focus is on.
    pub fn key_focused_tray_icon(&self) -> Option<u64> {
        let element = self.key_focused(self.shown())?;
        matches!(element.kind, ModuleKind::TrayIcon(_)).then(|| self.key_item(element))
    }

    /// Where a click on the focused element lands: its middle, and on the
    /// media controls the part that opens their panel, or plays.
    pub fn key_focus_point(&self) -> Option<LogicalPoint> {
        let layout = self.shown();
        let element = self.key_focused(layout)?;
        let rect = match element.kind {
            ModuleKind::Media => {
                let parts = chip_parts(&self.spec, element.visual, layout.media_fit);
                parts.rect_of(MediaPart::Title).or_else(|| parts.rect_of(MediaPart::PlayPause)).unwrap_or(element.visual)
            }
            _ => element.visual,
        };
        Some(LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 })
    }

    /// Draw the ring round the focused element of `layout`, found in `whole`
    /// while a glide leaves some of it to other layers: round the icon on a
    /// dock, and inside the band on a strip.
    pub(super) fn draw_key_focus(
        &self,
        context: &mut RenderContext<'_>,
        (layout, whole): (&BarLayout, &BarLayout),
        palette: &Palette,
    ) -> Result<(), RenderError> {
        if self.key_focus.is_none() {
            return Ok(());
        }
        let Some(focused) = self.key_focused(whole) else {
            return Ok(());
        };
        let Some(element) = layout.elements.iter().find(|element| element.path == focused.path) else {
            return Ok(());
        };
        let (bounds, radius) = match layout.dock_plate() {
            Some((_, step)) => {
                let tile = tile_rect(element.visual, step);
                (tile, tile.width() * TILE_ROUNDING)
            }
            None => (within_band(element.visual, context.bar_size().height), STRIP_RADIUS),
        };
        draw_focus_ring(context, palette, self.spec.aesthetic, bounds, radius)
    }
}

/// `visual` with room for its ring inside a strip `band` high.
fn within_band(visual: LogicalRect, band: f32) -> LogicalRect {
    let room = RING_REACH + STRIP_INSET;
    LogicalRect {
        left: visual.left + SIDE_INSET,
        top: visual.top.max(room),
        right: visual.right - SIDE_INSET,
        bottom: visual.bottom.min(band - room),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KeyMove, moved};

    #[test]
    fn the_focus_goes_round_at_both_ends_and_starts_at_the_one_it_comes_from() {
        assert_eq!([KeyMove::Next, KeyMove::First].map(|to| moved(None, 4, to)), [0, 0]);
        assert_eq!([KeyMove::Previous, KeyMove::Last].map(|to| moved(None, 4, to)), [3, 3]);
        assert_eq!([0, 1, 3].map(|at| moved(Some(at), 4, KeyMove::Next)), [1, 2, 0]);
        assert_eq!([0, 1, 3].map(|at| moved(Some(at), 4, KeyMove::Previous)), [3, 0, 2]);
        assert_eq!([KeyMove::First, KeyMove::Last].map(|to| moved(Some(2), 4, to)), [0, 3]);
        assert_eq!([KeyMove::Next, KeyMove::Previous].map(|to| moved(Some(0), 1, to)), [0, 0], "alone it stays");
    }
}
