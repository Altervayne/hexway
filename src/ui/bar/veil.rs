//! The bar's hover, on the compositor: a warm veil over the hovered element
//! that lands on the hover colour at its strength. A rounded plate's veil is a
//! solid layer that glides between neighbours; a chamfered or hexagonal
//! plate's is painted in its shape and fades in place. The bar keeps
//! ClearType, since nothing it draws becomes translucent. Over an element
//! that has a plate at rest (the overflow tile) the veil is lighter, so both
//! land on the same hover colour. The veil moves only when the hovered
//! element changes, never at rest.

// Submodules.
#[cfg(test)]
mod veil_tests;

// -- Crate Imports --
use super::Bar;
use super::layout::PlacedElement;
use super::plates::plate_shape;
use super::spec::{BarLook, ModuleKind};
use super::window_list::OVERFLOW_KEY;
use crate::render::theme::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette};
use crate::ui::widgets::{MediaPart, button_plate};
use crate::render::{
    DpiScale, Easing, Error as RenderError, Fill, GlyphFinish, LayerKey, LayerMotion, LayerPainter,
    LayerScene, LayerSpec, LogicalPoint, RenderContext, Shape, Timing,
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
    /// The strength the painted veil was last drawn at.
    painted_strength: f32,
}

/// Paint the veil over `shape` at `strength` straight onto the frame, as
/// either layer shows it: a rounded plate's solid veil and any other plate's
/// painted one land on the same colour.
pub(super) fn paint_veil(
    context: &mut RenderContext<'_>,
    shape: &Shape,
    strength: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    context.fill_shape(shape, Fill::Solid(palette.hover_veil.with_alpha(strength)))
}

impl Bar {
    /// The shape of the plate under the pointer, when one is hovered and not
    /// pressed, and the veil's strength over it.
    pub(super) fn hovered_plate(&self, palette: &Palette) -> Option<(Shape, f32)> {
        let hovered = self
            .interaction
            .hovered
            .filter(|_| self.interaction.pressed.is_none())?;
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.path == hovered)?;
        // The dock paints its hovered plate behind the icon, with the button.
        if self.spec.is_dock() {
            return None;
        }
        let container = self.layout.containers.get(element.container)?.kind;
        let look = BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
            badges: self.badge_look(),
        };
        let rests_on_plate =
            element.kind == ModuleKind::WindowList && element.path.item == OVERFLOW_KEY;
        let strength = if rests_on_plate {
            HOVER_VEIL_ON_PLATE
        } else {
            HOVER_VEIL_ON_SURFACE
        };
        if element.kind == ModuleKind::Media {
            let shape = match self.media_hover_target(element)? {
                (MediaPart::Title, visual) => plate_shape(&PlacedElement { visual, ..*element }, container, &look),
                (_, rect) => button_plate(&self.spec, rect),
            };
            return Some((shape, strength));
        }
        Some((plate_shape(element, container, &look), strength))
    }

    /// The veil's layers for this frame.
    fn veil_scene(&mut self, palette: &Palette) -> LayerScene {
        let hovered = self.hovered_plate(palette);
        let target = hovered.map(|(shape, _)| shape);
        let strength = hovered.map_or(HOVER_VEIL_ON_SURFACE, |(_, strength)| strength);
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
                layers.extend(solid(shape, strength, motion));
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
                self.veil.painted_strength = strength;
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
        self.bar.draw(context, self.palette)?;
        self.bar.loading.take_from(None, context);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let mut layers = self.bar.island_scene();
        layers.extend(self.bar.glide_layers(std::time::Instant::now()));
        let mut above = self.bar.veil_scene(self.palette).layers;
        above.extend(self.bar.dot_scene(self.palette));
        above.extend(self.bar.list_scene(self.palette, self.scale));
        above.extend(self.bar.underline_scene(self.palette, self.scale));
        above.extend(self.bar.drag_layers());
        above.extend(self.bar.reveal_scene(self.palette, self.scale));
        above.retain(|layer| !self.bar.on_hidden_island(layer.bounds));
        layers.extend(above);
        let mut loading = std::mem::take(&mut self.bar.loading);
        let bar = &*self.bar;
        loading.place(&mut layers, &|_, bounds| !bar.on_hidden_island(bounds));
        self.bar.loading = loading;
        LayerScene { layers }
    }

    fn settled_scene(&mut self) -> Option<LayerScene> {
        let mut loading = std::mem::take(&mut self.bar.loading);
        let bar = &*self.bar;
        let settled = loading.settled(&|_, bounds| !bar.on_hidden_island(bounds));
        self.bar.loading = loading;
        settled
    }

    fn paint_layer(
        &mut self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        let finish = if self.bar.spec.is_console() {
            GlyphFinish::Square
        } else {
            GlyphFinish::Round
        };
        let ink = self.palette.text_secondary;
        if self.bar.loading.paint(key, context, ink, finish)? {
            return Ok(());
        }
        if self.bar.paint_island_layer(key, context, self.palette)? {
            self.bar.loading.take_from(Some(key), context);
            return Ok(());
        }
        if self.bar.paint_drag_layer(key, context, self.palette)?
            || self.bar.paint_glide_layer(key, context, self.palette)?
            || self.bar.paint_dot_layer(key, context, self.palette)?
        {
            return Ok(());
        }
        if key != PAINTED_KEY {
            return self.bar.paint_list_layer(key, context, self.palette);
        }
        match self.bar.veil.last_painted {
            Some(shape) => paint_veil(context, &shape, self.bar.veil.painted_strength, self.palette),
            None => Ok(()),
        }
    }
}
