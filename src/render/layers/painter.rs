//! What draws a window that has layers.

// -- Crate Imports --
use super::spec::{LayerKey, LayerScene};
use crate::render::Error;
use crate::render::render_context::RenderContext;

/// Paints a window with layers: its base content, the scene of layers above
/// it (asked after the base is drawn, so it can follow what was measured
/// there), each painted layer the scene marks, and the scene once more when
/// painting those layers changed what it holds.
pub trait LayerPainter {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), Error>;
    fn scene(&mut self) -> LayerScene;
    fn paint_layer(&mut self, key: LayerKey, context: &mut RenderContext<'_>) -> Result<(), Error>;

    /// The scene again, after the layers are painted, when what they drew
    /// changed it; it lands in the same commit.
    fn settled_scene(&mut self) -> Option<LayerScene> {
        None
    }
}
