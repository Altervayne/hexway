//! What a popped-out bar needs of its last frame: the islands that take the
//! pointer while it shows, where its Start button sits along it, and where
//! the window buttons that want attention sit, for the beads on its line.

// -- Crate Imports --
use super::Bar;
use super::layout::ContainerKind;
use super::spec::{ModuleKind, Orientation};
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

    /// The middle of each window button that wants attention, along the bar.
    pub fn attention_centres(&self) -> Vec<f32> {
        self.layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
            .filter(|element| {
                self.window_list
                    .slot(element.path.item)
                    .is_some_and(|slot| slot.attention)
            })
            .map(|element| {
                let (start, end) = self.along(element.visual);
                (start + end) / 2.0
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
