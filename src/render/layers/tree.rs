//! A window's layers above its base content, kept in step with the scene `ui`
//! describes: new keys are created, changed ones settle with their motion,
//! missing ones are removed, or fade out first as they last showed when they
//! leave with a fade (above the rest, gone at a later scene once it has run,
//! and back from where they are if the scene asks for them again), and the
//! stacking follows the scene's order.
//! Every change lands in the window's next commit, with its frame. The tree
//! holds device objects only: a rebuilt device starts with an empty tree, and
//! the next scene rebuilds it without motion.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::IDCompositionVisual;

// -- Crate Imports --
use super::motion::{MotionScale, Timing};
use super::realized::{Placement, RealizedLayer};
use super::spec::{LayerKey, LayerScene};
use crate::render::Error;
use crate::render::device::RenderDevice;
use crate::render::geometry::{DpiScale, LogicalPoint};
use crate::render::render_context::{RenderContext, draw_error};

/// The scale a scene is realized at, whether it moves, and where the
/// window's content origin sits in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::render) struct LayerFrame {
    pub(in crate::render) dpi: u32,
    pub(in crate::render) motion_scale: MotionScale,
    pub(in crate::render) origin: LogicalPoint,
}

/// A window's realized layers, in stacking order.
#[derive(Default)]
pub(in crate::render) struct LayerTree {
    layers: Vec<RealizedLayer>,
    /// Layers a scene left out, fading as they last showed until each is
    /// done, above the rest.
    leaving: Vec<(RealizedLayer, Instant)>,
}

/// How a layer gone from its scene leaves under `motion_scale`: its fade,
/// or none when it goes at once.
fn leaving_fade(leave: Option<Timing>, motion_scale: MotionScale) -> Option<Timing> {
    leave.map(|timing| motion_scale.apply(timing)).filter(|timing| !timing.is_instant())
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
        let LayerFrame { dpi, motion_scale, origin } = frame;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let now = Instant::now();
        let previous_order: Vec<LayerKey> =
            self.layers.iter().map(|layer| layer.spec.key).collect();
        // A layer whose fade has run goes.
        let fading = self.leaving.len();
        self.leaving.retain(|(_, done)| *done > now);
        let mut restack = self.leaving.len() != fading;
        let mut old = std::mem::take(&mut self.layers);
        let mut next = Vec::with_capacity(scene.layers.len());
        for spec in &scene.layers {
            let placement = Placement::of(spec, scale, origin);
            let existing = old
                .iter()
                .position(|layer| layer.spec.key == spec.key && layer.holds(spec))
                .map(|index| old.remove(index));
            // Back in the scene mid-fade, it arrives again on its objects.
            let revived = match existing {
                Some(_) => None,
                None => self
                    .leaving
                    .iter()
                    .position(|(layer, _)| layer.spec.key == spec.key && layer.holds(spec))
                    .map(|index| self.leaving.remove(index).0),
            };
            restack |= revived.is_some();
            let created = existing.is_none();
            let mut layer = match existing.or(revived) {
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
        restack |= order != previous_order || !old.is_empty();
        for mut layer in old {
            if let Some(fade) = leaving_fade(layer.spec.leave, motion_scale) {
                let done = layer.fade_out(render_device, fade, now)?;
                self.leaving.push((layer, done));
            }
        }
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
            for layer in self.layers.iter().chain(self.leaving.iter().map(|(layer, _)| layer)) {
                root.AddVisual(&layer.holder, true, below)
                    .map_err(draw_error)?;
                below = &layer.holder;
            }
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::leaving_fade;
    use crate::render::{Easing, MotionScale, Timing};

    #[test]
    fn a_layer_leaves_with_its_fade_unless_it_has_none_or_motion_is_off() {
        let menu = Timing::new(83, Easing::Accelerate);
        assert_eq!(leaving_fade(Some(menu), MotionScale::Full), Some(menu));
        assert_eq!(leaving_fade(Some(menu), MotionScale::Reduced), Some(menu), "a fade keeps its length");
        assert_eq!(leaving_fade(Some(menu), MotionScale::Off), None, "off: gone at once");
        assert_eq!(leaving_fade(None, MotionScale::Full), None, "no fade asked: gone at once");
    }
}
