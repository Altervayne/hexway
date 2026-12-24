//! The bar's side of the window list: taking the application's view of it
//! and the breaths it hands over, saying which icons its buttons want at the
//! bar's scale, finding the button under a point and where a button sits,
//! and which slots the overflow tile holds. Everything reads the last frame's
//! layout, so it matches the screen.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::Bar;
use super::call_breaths::take_breaths;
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
    /// The cell that folds a hive's member rows out or back.
    Expand(u64),
    /// A closed member's row under its hive, by the row's key.
    ClosedMember { hive: u64, row: u64 },
}

impl Bar {
    /// Take the application's view of the list. Returns whether what the bar
    /// shows changed, so the caller repaints only then: a title counts only
    /// where the buttons draw titles as laid out now (a Wide bar's rows
    /// always do, adaptive buttons only while their labels fit).
    pub fn set_window_list(&mut self, view: WindowListView) -> bool {
        self.set_window_list_at(view, Instant::now())
    }

    /// Take the application's view of the list, as it stands at `now`.
    pub(super) fn set_window_list_at(&mut self, view: WindowListView, now: Instant) -> bool {
        let titles_drawn = self.spec.is_wide() || self.layout.list_labelled;
        // The breaths it hands over are taken at once, and the view is kept
        // still: a breath alone repaints, once.
        let (handed, view) = take_breaths(view);
        let breathes = !handed.is_empty();
        self.list_layers.called = breathes;
        self.list_layers.handed.extend(handed.into_iter().map(|(key, generation)| (key, generation, now)));
        // A progress value that draws the same lanes is taken but repaints
        // nothing.
        let alike = self.only_lanes_alike(&view);
        self.before_view_lands(&view);
        (self.window_list.offer(view, titles_drawn) && !alike) || breathes
    }

    /// The icons the list's buttons and the Start button want, at the
    /// pixel size they draw at.
    pub fn wanted_window_icons(&self, scale: DpiScale) -> Vec<IconRequest> {
        let cross = cross_frame(&self.spec).element_cross;
        let sides = if self.spec.is_dock() {
            self.dock_icon_sides()
        } else if self.spec.is_wide() || cross >= 32.0 {
            vec![24.0]
        } else if cross >= 28.0 {
            vec![20.0]
        } else {
            vec![16.0]
        };
        let sizes: Vec<u32> = sides.into_iter().map(|side| scale.logical_to_physical(side).max(1) as u32).collect();
        let mut wanted: Vec<IconRequest> = Vec::new();
        let icons = self.window_list.shown().slots.iter().filter_map(|slot| slot.icon.as_ref());
        for (of, pixels) in icons.flat_map(|of| sizes.iter().map(move |pixels| (of, *pixels))) {
            let key = icon_key(of, pixels);
            if !wanted.iter().any(|request| request.key == key) {
                wanted.push(IconRequest {
                    key,
                    of: of.clone(),
                    pixels,
                });
            }
        }
        // A hive's member rows show their apps' icons at 16.
        let row_pixels = scale.logical_to_physical(16.0).max(1) as u32;
        let rows = self.window_list.shown().slots.iter().flat_map(|slot| &slot.children);
        for of in rows.filter_map(|child| child.member.as_ref()?.icon.as_ref()) {
            let key = icon_key(of, row_pixels);
            if !wanted.iter().any(|request| request.key == key) {
                wanted.push(IconRequest {
                    key,
                    of: of.clone(),
                    pixels: row_pixels,
                });
            }
        }
        wanted.extend(self.wanted_start_picture(scale));
        wanted.extend(self.grown_start_picture(scale));
        wanted
    }

    /// The Start button's own picture as the last frame placed it, at
    /// `scale`; none before the first frame.
    pub fn wanted_start_picture(&self, scale: DpiScale) -> Option<IconRequest> {
        self.start_picture_at(scale, 1.0)
    }

    /// The Start button's own picture `grown` times as large as at rest.
    pub(super) fn start_picture_at(&self, scale: DpiScale, grown: f32) -> Option<IconRequest> {
        let picture = self.start_picture.borrow();
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.kind == ModuleKind::StartButton)?;
        picture
            .as_ref()?
            .request(&self.spec, (self.start_picture_box(element.visual), element.compact), (scale, grown))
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
        let path = self.hit_test(position)?;
        self.is_window_path(path).then(|| self.hit_of(path.item))
    }

    /// Where a slot's button sits, or the overflow tile's, in bar-local DIPs,
    /// a dock's row at rest.
    pub fn window_button_rect(&self, hit: WindowButtonHit) -> Option<LogicalRect> {
        self.window_elements()
            .find(|element| self.hit_of(element.path.item) == hit)
            .map(|element| element.visual)
    }

    /// Where that button stands as the last frame drew it: in a grown dock, with
    /// its icon's own top.
    pub fn shown_button_rect(&self, hit: WindowButtonHit) -> Option<LogicalRect> {
        self.shown_window_elements()
            .find(|element| self.hit_of(element.path.item) == hit)
            .map(|element| self.stood_on(element))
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
                None if child.member.is_some() => WindowButtonHit::ClosedMember {
                    hive: slot.key,
                    row: child.key,
                },
                None => WindowButtonHit::NewWindow(slot.key),
            },
            None => WindowButtonHit::Slot(item),
        }
    }

    /// A click on a Wide bar's hive row at `position`: on its far cell, the
    /// cell that folds its members out.
    pub(super) fn expand_hit(&self, hit: WindowButtonHit, position: LogicalPoint) -> WindowButtonHit {
        let WindowButtonHit::Slot(key) = hit else {
            return hit;
        };
        let hive = self.window_list.slot(key).is_some_and(|slot| slot.hive.is_some());
        let on_cell = self.window_elements().any(|element| {
            element.path.item == key && super::hives::expand_cell(element.visual).contains(position)
        });
        if self.spec.is_wide() && hive && on_cell {
            WindowButtonHit::Expand(key)
        } else {
            hit
        }
    }

    pub(super) fn window_elements(&self) -> impl Iterator<Item = &super::layout::PlacedElement> {
        self.layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
    }
}
