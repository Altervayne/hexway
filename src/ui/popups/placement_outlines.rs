//! Where a hive's windows land on one screen, while they move: each zone a
//! faint fill of the accent with a frame one device pixel thick, inset a
//! little from the zone, every part a solid layer. The window's own surface
//! draws nothing, so outlining a whole screen costs no screen-sized paint.

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LayerKey, LayerPainter, LayerScene, LayerSpec, LogicalRect,
    RenderContext,
};

/// How far a zone's outline stands in from the zone.
const ZONE_INSET: f32 = 4.0;
/// The fill's strength over the screen.
const FILL_STRENGTH: f32 = 0.08;

/// The outlines of one screen.
pub struct OutlinePainter {
    /// Each zone, in the window's DIPs.
    pub zones: Vec<LogicalRect>,
    pub color: Color,
    /// One device pixel in DIPs, read when the base is drawn.
    pixel: f32,
}

impl OutlinePainter {
    pub fn new(zones: Vec<LogicalRect>, color: Color) -> OutlinePainter {
        OutlinePainter {
            zones,
            color,
            pixel: 1.0,
        }
    }
}

impl LayerPainter for OutlinePainter {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.pixel = context.dpi_scale().device_pixel();
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let mut scene = LayerScene::default();
        let pixel = self.pixel;
        for (index, zone) in self.zones.iter().enumerate() {
            let zone = LogicalRect {
                left: zone.left + ZONE_INSET,
                top: zone.top + ZONE_INSET,
                right: zone.right - ZONE_INSET,
                bottom: zone.bottom - ZONE_INSET,
            };
            if zone.right <= zone.left || zone.bottom <= zone.top {
                continue;
            }
            let edges = [
                LogicalRect {
                    bottom: zone.top + pixel,
                    ..zone
                },
                LogicalRect {
                    top: zone.bottom - pixel,
                    ..zone
                },
                LogicalRect {
                    right: zone.left + pixel,
                    ..zone
                },
                LogicalRect {
                    left: zone.right - pixel,
                    ..zone
                },
            ];
            let base = (index as u32) * 5;
            scene.layers.push(
                LayerSpec::solid(LayerKey(base), self.color, zone, 0.0).with_opacity(FILL_STRENGTH),
            );
            for (at, edge) in edges.into_iter().enumerate() {
                scene.layers.push(LayerSpec::solid(
                    LayerKey(base + 1 + at as u32),
                    self.color,
                    edge,
                    0.0,
                ));
            }
        }
        scene
    }

    fn paint_layer(
        &mut self,
        _key: LayerKey,
        _context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        Ok(())
    }
}
