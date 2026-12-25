//! What a popped-out bar needs of its last frame: the islands that take the
//! pointer while it shows, where its Start button sits along it, and where
//! the window buttons that call for the person sit, for the beads on its line.

// -- Crate Imports --
use super::Bar;
use super::spec::{ModuleKind, Orientation};
use super::window_list::CallKind;
use crate::render::LogicalRect;

impl Bar {
    /// The islands of the last frame, or `None` for a docked bar, which
    /// takes the pointer across its whole band.
    pub fn island_rects(&self) -> Option<Vec<LogicalRect>> {
        if !self.spec.is_islands() {
            return None;
        }
        Some(
            self.layout
                .containers
                .iter()
                .filter(|container| container.kind.floats())
                .map(|container| container.bounds)
                .collect(),
        )
    }

    /// Where the Start button runs along the bar, start and end, in DIPs.
    pub fn start_span(&self) -> Option<(f32, f32)> {
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.kind == ModuleKind::StartButton)?;
        Some(self.along(element.visual))
    }

    /// The middle of each window button that calls for the person, along
    /// the bar, with its call.
    pub fn call_beads(&self) -> Vec<(f32, CallKind)> {
        self.layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
            .filter_map(|element| {
                let call = self.window_list.slot(element.path.item)?.badge.call?;
                let (start, end) = self.along(element.visual);
                Some(((start + end) / 2.0, call.kind))
            })
            .collect()
    }

    /// The dock's plate at rest, from the last frame, in its window's DIPs:
    /// `None` on any other bar, or before a frame.
    pub fn dock_rest(&self) -> Option<LogicalRect> {
        self.layout.dock_plate().map(|(plate, _)| plate)
    }

    /// The middle of each icon of a dock whose app calls or flashes, at rest,
    /// with its call: the "+N" tile's stands for the apps folded into it.
    pub fn dock_calls(&self) -> Vec<(f32, CallKind)> {
        self.window_elements()
            .filter_map(|element| {
                let key = element.path.item;
                let flashes = self.window_list.slot(key).is_some_and(|slot| slot.attention);
                let call = self.element_call(key, &[]).map(|(call, _)| call.kind);
                let kind = call.or(flashes.then_some(CallKind::Attention))?;
                let (start, end) = self.along(element.visual);
                Some(((start + end) / 2.0, kind))
            })
            .collect()
    }

    /// The bar's length along its edge, from the last frame, in DIPs.
    pub fn length(&self) -> f32 {
        match self.spec.orientation() {
            Orientation::Horizontal => self.bar_size.width,
            Orientation::Vertical => self.bar_size.height,
        }
    }

    /// Where `rect` runs along the bar's length.
    fn along(&self, rect: LogicalRect) -> (f32, f32) {
        match self.spec.orientation() {
            Orientation::Horizontal => (rect.left, rect.right),
            Orientation::Vertical => (rect.top, rect.bottom),
        }
    }
}
