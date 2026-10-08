//! The bar's hover, on the compositor: a warm veil over the hovered element
//! that lands on the hover colour at its strength. A rounded plate's veil is a
//! solid layer that glides between neighbours; a chamfered or hexagonal
//! plate's is painted in its shape and fades in place. The bar keeps
//! ClearType, since nothing it draws becomes translucent. The veil moves only
//! when the hovered element changes, never at rest.

// -- Crate Imports --
use super::Bar;
use super::plates::plate_shape;
use super::spec::BarLook;
use crate::render::theme::{HOVER_VEIL_ON_SURFACE, Palette};
use crate::render::{
    DpiScale, Easing, Error as RenderError, Fill, LayerKey, LayerMotion, LayerPainter, LayerScene,
    LayerSpec, LogicalPoint, RenderContext, Shape, Timing,
};

const SOLID_KEY: LayerKey = LayerKey(20);
const PAINTED_KEY: LayerKey = LayerKey(21);
const ARRIVE: Timing = Timing::new(83, Easing::Linear);
const GLIDE: Timing = Timing::new(83, Easing::Decelerate);
const LEAVE: Timing = Timing::new(150, Easing::Linear);

/// What the veil showed last, so the next scene knows how to move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct BarVeil {
    target: Option<Shape>,
    /// The last rounded plate and the last other shape it covered, which a
    /// leaving veil fades out over.
    last_solid: Option<Shape>,
    last_painted: Option<Shape>,
}

impl Bar {
    /// The shape of the plate under the pointer, when one is hovered and not
    /// pressed.
    fn hovered_plate(&self, palette: &Palette) -> Option<Shape> {
        let hovered = self
            .interaction
            .hovered
            .filter(|_| self.interaction.pressed.is_none())?;
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.path == hovered)?;
        let container = self.layout.containers.get(element.container)?.kind;
        let look = BarLook {
            palette,
            spec: &self.spec,
        };
        Some(plate_shape(element, container, &look))
    }

    /// The veil's layers for this frame.
    fn veil_scene(&mut self, palette: &Palette) -> LayerScene {
        let target = self.hovered_plate(palette);
        let previous = self.veil.target;
        let changed = target != previous;
        self.veil.target = target;
        let mut layers = Vec::new();
        let solid = |shape: Shape, opacity: f32, motion| match shape {
            Shape::RoundedRect { bounds, radius } => Some(
                LayerSpec::solid(SOLID_KEY, palette.hover_veil, bounds, radius)
                    .with_opacity(opacity)
                    .with_motion(motion),
            ),
            _ => None,
        };
        let arrive = LayerMotion::From {
            opacity: 0.0,
            offset: LogicalPoint { x: 0.0, y: 0.0 },
            timing: ARRIVE,
        };
        let still = |motion| if changed { motion } else { LayerMotion::None };

        // The solid veil: glide from a rounded plate to the next, arrive, or leave.
        match target {
            Some(shape @ Shape::RoundedRect { .. }) => {
                let from_rounded = matches!(previous, Some(Shape::RoundedRect { .. }));
                let motion = still(if from_rounded {
                    LayerMotion::Glide(GLIDE)
                } else {
                    arrive
                });
                layers.extend(solid(shape, HOVER_VEIL_ON_SURFACE, motion));
                self.veil.last_solid = Some(shape);
            }
            _ => {
                if let Some(last) = self.veil.last_solid {
                    layers.extend(solid(last, 0.0, still(LayerMotion::Glide(LEAVE))));
                }
            }
        }
        // The painted veil, in the plate's own shape.
        match target {
            Some(shape) if !matches!(shape, Shape::RoundedRect { .. }) => {
                let spec = LayerSpec::painted(PAINTED_KEY, shape.bounds(), changed);
                layers.push(spec.with_motion(still(arrive)));
                self.veil.last_painted = Some(shape);
            }
            _ => {
                if let Some(last) = self.veil.last_painted {
                    let spec =
                        LayerSpec::painted(PAINTED_KEY, last.bounds(), false).with_opacity(0.0);
                    layers.push(spec.with_motion(still(LayerMotion::Glide(LEAVE))));
                }
            }
        }
        LayerScene { layers }
    }
}

/// Draws a bar with its veil.
pub struct BarPainter<'a> {
    pub bar: &'a mut Bar,
    pub palette: &'a Palette,
    /// The bar's scale, which the window list's marks snap to.
    pub scale: DpiScale,
}

impl LayerPainter for BarPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.bar.draw(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        let mut scene = self.bar.veil_scene(self.palette);
        scene
            .layers
            .extend(self.bar.list_scene(self.palette, self.scale));
        scene
    }

    fn paint_layer(
        &mut self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        if key != PAINTED_KEY {
            return self.bar.paint_list_layer(key, context, self.palette);
        }
        match self.bar.veil.last_painted {
            Some(shape) => {
                let veil = self.palette.hover_veil.with_alpha(HOVER_VEIL_ON_SURFACE);
                context.fill_shape(&shape, Fill::Solid(veil))
            }
            None => Ok(()),
        }
    }
}
