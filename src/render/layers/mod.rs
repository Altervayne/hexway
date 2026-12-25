//! Layers and motion: the composition visuals above a window's base content,
//! described by `ui` as a scene and realized here, and the motion they arrive
//! with. Everything runs on the compositor: no frame loop, no repaint per
//! frame, and every animation ends.

// Submodules.
mod animation;
mod arrival;
mod bodies;
mod clip;
mod motion;
mod painter;
mod realized;
mod reveal;
#[cfg(test)]
mod scale_cost_tests;
mod spec;
mod tree;

pub(in crate::render) use animation::animate_property;
pub(in crate::render) use motion::Tween;
pub use motion::{Easing, MotionScale, Timing};
pub use painter::LayerPainter;
pub use reveal::RevealEdge;
#[cfg(test)]
pub use spec::LayerContent;
pub use spec::{LayerKey, LayerMotion, LayerScene, LayerSpec};
pub(in crate::render) use tree::{LayerFrame, LayerTree};
