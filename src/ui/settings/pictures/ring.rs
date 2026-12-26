//! The quick ring's two shapes with six items, the first at the top and the
//! second one under the pointer: hexagons about the hub, or plates on stalks.

// -- Crate Imports --
use super::sketch::Sketch;
use crate::render::Error as RenderError;
use crate::render::theme::Palette;
use crate::ring::Shape as RingShape;

const ITEMS: usize = 6;
/// The item under the pointer.
const HOT: usize = 1;
/// The ring's own measures (`ring::geometry`): the hub, a comb's cell and how
/// far its centre stands from the hub's.
const HUB: f32 = 34.0;
const CELL: f32 = 49.0;
const ORBIT: f32 = 102.0;
/// Where each plate stands: its side, and how far down from the hub.
const PLATES: [(f32, f32); ITEMS] = [(0.0, -114.0), (1.0, -53.0), (1.0, 53.0), (0.0, 114.0), (-1.0, 53.0), (-1.0, -53.0)];
const PLATE: (f32, f32) = (160.0, 38.0);

/// The corners of a hexagon of `radius` about `center`, one of them up when
/// `pointed`.
fn hexagon((x, y): (f32, f32), radius: f32, pointed: bool) -> [(f32, f32); 6] {
    std::array::from_fn(|index| {
        let turn = (index as f32 * 60.0 + if pointed { -90.0 } else { 0.0 }).to_radians();
        (x + radius * turn.cos(), y + radius * turn.sin())
    })
}

/// The way to item `index`: its sine and cosine, clockwise from up.
fn way(index: usize) -> (f32, f32) {
    (index as f32 * 60.0).to_radians().sin_cos()
}

impl Sketch<'_, '_> {
    pub(super) fn ring(&mut self, palette: &Palette, shape: RingShape, (width, height): (f32, f32)) -> Result<(), RenderError> {
        let center = (width / 2.0, height / 2.0);
        let scale = match shape {
            RingShape::Comb => self.comb(palette, center, (height - 6.0) / 302.0)?,
            RingShape::Signposts => self.signposts(palette, center, ((height - 6.0) / 270.0).min((width - 8.0) / 520.0))?,
        };
        let hub = hexagon(center, HUB * scale, false);
        self.polygon(&hub, palette.surface_control)?;
        self.polygon_edge(&hub, palette.accent)
    }

    fn comb(&mut self, palette: &Palette, center: (f32, f32), scale: f32) -> Result<f32, RenderError> {
        for index in 0..ITEMS {
            let (sine, cosine) = way(index);
            let (x, y) = (center.0 + sine * ORBIT * scale, center.1 - cosine * ORBIT * scale);
            let cell = hexagon((x, y), CELL * scale, true);
            self.polygon(&cell, palette.surface_raised)?;
            self.polygon_edge(&cell, if index == HOT { palette.accent } else { palette.stroke_strong })?;
            self.app(index, (x - 5.0, y - 6.5), 10.0)?;
            self.fill((x - 5.5, y + 5.5, 11.0, 2.0), 1.0, palette.text_primary)?;
        }
        Ok(scale)
    }

    fn signposts(&mut self, palette: &Palette, center: (f32, f32), scale: f32) -> Result<f32, RenderError> {
        let (wide, high) = (PLATE.0 * scale, (PLATE.1 * scale).max(13.0));
        for (index, (side, down)) in PLATES.into_iter().enumerate() {
            let (sine, cosine) = way(index);
            let middle = center.1 + down * scale;
            let away = (42.0 + 54.0 * sine.powi(4)) * scale;
            let left = match side {
                side if side > 0.0 => center.0 + away,
                side if side < 0.0 => center.0 - away - wide,
                _ => center.0 - wide / 2.0,
            };
            let foot = match side {
                side if side > 0.0 => (left, middle),
                side if side < 0.0 => (left + wide, middle),
                _ => (center.0, middle - down.signum() * high / 2.0),
            };
            let line = if index == HOT { palette.accent } else { palette.stroke_strong };
            let from = (center.0 + sine * 36.0 * scale, center.1 - cosine * 36.0 * scale);
            self.line(from, foot, 1.0, line)?;
            let plate = (left, middle - high / 2.0, wide, high);
            self.fill(plate, 3.0, palette.surface_raised)?;
            self.frame(plate, 3.0, line)?;
            self.app(index, (left + 3.0, middle - 4.5), 9.0)?;
            self.fill((left + 15.0, middle - 1.0, wide - 20.0, 2.0), 1.0, palette.text_primary)?;
        }
        Ok(scale)
    }
}
