//! A window's layers above its base content, kept in step with the scene `ui`
//! describes: new keys are created, changed ones settle with their motion,
//! missing ones are removed, and the stacking follows the scene's order.
//! Every change lands in the window's next commit, with its frame. The tree
//! holds device objects only: a rebuilt device starts with an empty tree, and
//! the next scene rebuilds it without motion.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::IDCompositionVisual;

// -- Crate Imports --
use super::motion::MotionScale;
use super::realized::{Placement, RealizedLayer};
use super::spec::{LayerKey, LayerScene};
use crate::render::Error;
use crate::render::device::RenderDevice;
use crate::render::geometry::DpiScale;
use crate::render::render_context::{RenderContext, draw_error};

/// The scale a scene is realized at, and whether it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::render) struct LayerFrame {
    pub(in crate::render) dpi: u32,
    pub(in crate::render) motion_scale: MotionScale,
}

/// A window's realized layers, in stacking order.
#[derive(Default)]
pub(in crate::render) struct LayerTree {
    layers: Vec<RealizedLayer>,
}

impl LayerTree {
    /// Bring the layers in line with `scene`, painting each painted layer that
    /// is new, resized, or marked dirty through `paint`. `root` holds `base`
    /// first, then every layer above it in scene order.
    pub(in crate::render) fn apply(
        &mut self,
        render_device: &RenderDevice,
        root: &IDCompositionVisual,
        base: &IDCompositionVisual,
        scene: &LayerScene,
        frame: LayerFrame,
        paint: &mut dyn FnMut(LayerKey, &mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let LayerFrame { dpi, motion_scale } = frame;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let now = Instant::now();
        let previous_order: Vec<LayerKey> =
            self.layers.iter().map(|layer| layer.spec.key).collect();
        let mut old = std::mem::take(&mut self.layers);
        let mut next = Vec::with_capacity(scene.layers.len());
        for spec in &scene.layers {
            let placement = Placement::of(spec, scale);
            let existing = old
                .iter()
                .position(|layer| layer.spec.key == spec.key && layer.holds(spec))
                .map(|index| old.remove(index));
            let created = existing.is_none();
            let mut layer = match existing {
                Some(layer) => layer,
                None => RealizedLayer::create(render_device, spec, placement, now)?,
            };
            let needs_paint =
                layer.settle(render_device, spec, placement, created, motion_scale, now)?;
            if needs_paint {
                let key = spec.key;
                layer.paint(render_device, dpi, &mut |context| paint(key, context))?;
            }
            next.push(layer);
        }
        let order: Vec<LayerKey> = next.iter().map(|layer| layer.spec.key).collect();
        let restack = order != previous_order || !old.is_empty();
        self.layers = next;
        if restack {
            self.restack(root, base)?;
        }
        Ok(())
    }

    /// Put `base` and every layer back under `root`, bottom to top.
    fn restack(&self, root: &IDCompositionVisual, base: &IDCompositionVisual) -> Result<(), Error> {
        // SAFETY: visuals of this thread's composition device; each is added
        // once, above the one before it.
        unsafe {
            root.RemoveAllVisuals().map_err(draw_error)?;
            root.AddVisual(base, false, None).map_err(draw_error)?;
            let mut below = base;
            for layer in &self.layers {
                root.AddVisual(&layer.holder, true, below)
                    .map_err(draw_error)?;
                below = &layer.holder;
            }
        }
        Ok(())
    }
}
