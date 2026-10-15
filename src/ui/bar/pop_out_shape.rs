//! What a popped-out bar needs of its last frame: the islands that take the
//! pointer while it shows, where its Start button sits along it, and where
//! the window buttons that call for the person sit, for the beads on its line.

// -- Crate Imports --
use super::Bar;
use super::layout::ContainerKind;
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
                .filter(|container| matches!(container.kind, ContainerKind::Island { .. }))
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
