//! The bar's side of the window list: taking the application's view of it,
//! saying which icons its buttons want at the bar's scale, finding the button
//! under a point and where a button sits, and which slots the overflow tile
//! holds. Everything reads the last frame's layout, so it matches the screen.

// -- Crate Imports --
use super::Bar;
use super::metrics::cross_frame;
use super::spec::ModuleKind;
use super::window_list::{OVERFLOW_KEY, WindowListView};
use crate::render::{DpiScale, LogicalPoint, LogicalRect};
use crate::ui::start::{IconRequest, icon_key};

/// A window button under the pointer: the slot's key, the overflow tile, or
/// on a Wide bar a window's row or the "New window" row under a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButtonHit {
    Slot(u64),
    Overflow,
    Child { slot: u64, window: isize },
    NewWindow(u64),
}

impl Bar {
    /// Take the application's view of the list. Returns whether what the bar
    /// shows changed, so the caller repaints only then: a title counts only
    /// where the buttons draw titles as laid out now (a Wide bar's rows
    /// always do, adaptive buttons only while their labels fit).
    pub fn set_window_list(&mut self, view: WindowListView) -> bool {
        let titles_drawn = self.spec.is_wide() || self.layout.list_labelled;
        self.window_list.offer(view, titles_drawn)
    }

    /// The icons the list's buttons want, at the pixel size they draw at.
    pub fn wanted_window_icons(&self, scale: DpiScale) -> Vec<IconRequest> {
        let cross = cross_frame(&self.spec).element_cross;
        let side = if self.spec.is_wide() || cross >= 32.0 {
            24.0
        } else if cross >= 28.0 {
            20.0
        } else {
            16.0
        };
        let pixels = scale.logical_to_physical(side).max(1) as u32;
        let mut wanted: Vec<IconRequest> = Vec::new();
        for slot in &self.window_list.shown().slots {
            let Some(of) = &slot.icon else {
                continue;
            };
            let key = icon_key(of, pixels);
            if !wanted.iter().any(|request| request.key == key) {
                wanted.push(IconRequest {
                    key,
                    of: of.clone(),
                    pixels,
                });
            }
        }
        wanted
    }

    /// Whether the buttons draw their titles, as laid out last.
    pub fn titles_drawn(&self) -> bool {
        self.spec.is_wide() || self.layout.list_labelled
    }

    /// The window button the pointer rests on, from the last event; a
    /// placeholder is none.
    pub fn hovered_window_button(&self) -> Option<WindowButtonHit> {
        self.interaction
            .hovered
            .and_then(|path| self.window_hit(path))
    }

    /// The window button whose hit area holds `position`, in bar-local DIPs.
    pub fn window_button_at(&self, position: LogicalPoint) -> Option<WindowButtonHit> {
        let element = self
            .window_elements()
            .find(|element| element.hit.is_some_and(|hit| hit.contains(position)))?;
        Some(self.hit_of(element.path.item))
    }

    /// Where a slot's button sits, or the overflow tile's, in bar-local DIPs.
    pub fn window_button_rect(&self, hit: WindowButtonHit) -> Option<LogicalRect> {
        self.window_elements()
            .find(|element| self.hit_of(element.path.item) == hit)
            .map(|element| element.visual)
    }

    /// The slots the overflow tile holds, in order.
    pub fn overflow_slots(&self) -> Vec<u64> {
        let shown: Vec<u64> = self
            .window_elements()
            .map(|element| element.path.item)
            .collect();
        if !shown.contains(&OVERFLOW_KEY) {
            return Vec::new();
        }
        self.window_list
            .shown()
            .slots
            .iter()
            .map(|slot| slot.key)
            .filter(|key| !shown.contains(key))
            .collect()
    }

    pub(super) fn hit_of(&self, item: u64) -> WindowButtonHit {
        if item == OVERFLOW_KEY {
            return WindowButtonHit::Overflow;
        }
        match self.window_list.child(item) {
            Some((slot, child)) => match child.window {
                Some(window) => WindowButtonHit::Child {
                    slot: slot.key,
                    window,
                },
                None => WindowButtonHit::NewWindow(slot.key),
            },
            None => WindowButtonHit::Slot(item),
        }
    }

    pub(super) fn window_elements(&self) -> impl Iterator<Item = &super::layout::PlacedElement> {
        self.layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
    }
}
