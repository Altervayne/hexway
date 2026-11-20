//! A grid of dots filled in one call: a tile of one pitch with a dot in its
//! corner is made once, in device pixels, and a bitmap brush that wraps it
//! covers the area, so the cost follows the area's size in tiles never in
//! dots drawn one by one.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BRUSH_PROPERTIES,
    D2D1_EXTEND_MODE_WRAP, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
};
use windows_numerics::Matrix3x2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalPoint, LogicalRect};
use super::render_context::{RenderContext, draw_error};
use crate::platform::ImagePixels;

/// The premultiplied BGRA pixels of a square tile `tile` pixels across with a
/// square dot of `dot` pixels in its top-left corner.
fn dot_tile(tile: u32, dot: u32, color: Color) -> Vec<u8> {
    let channel = |value: f32| (value * color.alpha * 255.0).round() as u8;
    let pixel = [channel(color.blue), channel(color.green), channel(color.red), (color.alpha * 255.0).round() as u8];
    let mut bytes = vec![0; tile as usize * tile as usize * 4];
    for row in 0..dot {
        for column in 0..dot {
            let at = (row * tile + column) as usize * 4;
            bytes[at..at + 4].copy_from_slice(&pixel);
        }
    }
    bytes
}

impl RenderContext<'_> {
    /// Fill `area` (bar-local DIPs, snapped to device pixels) with the dots
    /// of a grid in `color`: the first dot at `grid`, one every `pitch` DIPs
    /// along both axes, each `side` DIPs across. The pitch and the dot are
    /// whole device pixels; a dot at the area's edge is cut by it.
    pub fn fill_dots(&mut self, area: LogicalRect, (grid, pitch, side): (LogicalPoint, f32, f32), color: Color) -> Result<(), Error> {
        let pixel = self.scale.device_pixel();
        let tile = (pitch / pixel).round() as u32;
        let area = self.scale.snap_rect(area);
        if tile == 0 || area.width() <= 0.0 || area.height() <= 0.0 {
            return Ok(());
        }
        let dot = ((side / pixel).round() as u32).clamp(1, tile);
        let pixels = ImagePixels::new(tile, tile, dot_tile(tile, dot, color)).ok_or(Error::DrawFailed(0))?;
        let bitmap = self.device.create_bitmap(&pixels)?;
        let bitmap_properties = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        // The tile is stored at 96 DPI, so a pixel of it is a device pixel
        // once scaled, and the first dot lands on the snapped grid origin.
        let (left, top) = (self.bar_origin.x + self.scale.snap(grid.x), self.bar_origin.y + self.scale.snap(grid.y));
        let brush_properties =
            D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2::scale(pixel, pixel) * Matrix3x2::translation(left, top) };
        let rectangle = D2D_RECT_F {
            left: self.bar_origin.x + area.left,
            top: self.bar_origin.y + area.top,
            right: self.bar_origin.x + area.right,
            bottom: self.bar_origin.y + area.bottom,
        };
        // SAFETY: one aliased fill with a brush over a bitmap of this device,
        // with per-primitive antialiasing restored at once.
        unsafe {
            let brush = self
                .context
                .CreateBitmapBrush(&bitmap, Some(&bitmap_properties), Some(&brush_properties))
                .map_err(draw_error)?;
            self.context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.context.FillRectangle(&rectangle, &brush);
            self.context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::dot_tile;
    use crate::render::{Color, LogicalPoint, LogicalRect, RenderDevice};

    const WHITE: Color = Color::from_rgb8(255, 255, 255);

    #[test]
    fn a_tile_holds_one_dot_in_its_corner_and_nothing_else() {
        let tile = dot_tile(4, 2, WHITE.with_alpha(0.5));
        let alphas: Vec<u8> = tile.chunks_exact(4).map(|pixel| pixel[3]).collect();
        assert_eq!(alphas, [128, 128, 0, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&tile[0..3], [128, 128, 128], "premultiplied");
    }

    /// Whether the pixel at `x`, `y` of a picture `side` across is covered.
    fn covered(bytes: &[u8], side: u32, (x, y): (u32, u32)) -> bool {
        bytes[((y * side + x) * 4 + 3) as usize] > 0
    }

    #[test]
    fn one_fill_puts_a_dot_on_every_pitch_from_the_grid_corner_and_none_between_at_every_scale() {
        let device = RenderDevice::new().expect("a render device");
        for (dpi, side, origin, pitch, dot) in [(96, 64, 3, 8, 1), (144, 96, 5, 12, 2), (192, 128, 6, 16, 2)] {
            let area = LogicalRect { left: 0.0, top: 0.0, right: side as f32 * 96.0 / dpi as f32, bottom: side as f32 * 96.0 / dpi as f32 };
            let grid = (LogicalPoint { x: 3.0, y: 3.0 }, 8.0, 1.0);
            let drawn = device.draw_pixels(side, dpi, |context| context.fill_dots(area, grid, WHITE)).expect("drawn");
            let bytes = drawn.bytes();
            for row in 0..side {
                for column in 0..side {
                    let (dx, dy) = (column as i64 - origin, row as i64 - origin);
                    let on = dx >= 0 && dy >= 0 && dx % pitch < dot && dy % pitch < dot;
                    assert_eq!(covered(bytes, side, (column, row)), on, "{dpi} dpi, pixel {column},{row}");
                }
            }
        }
    }
}
