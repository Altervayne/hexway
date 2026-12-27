//! The text calls of the drawing handle: measuring, caret stops, line
//! metrics, and drawing a line of text within its bounds, all through the
//! device's shared text core.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalRect, LogicalSize};
use super::render_context::RenderContext;
use super::text::text_error;
use super::text_style::{TextAlignment, TextStyle};

impl RenderContext<'_> {
    /// Measure `text` in `style`, in DIPs. A failure measures as nothing.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> LogicalSize {
        self.device
            .text_core()
            .measure_context()
            .measure_text(text, style)
    }

    /// The x of each caret stop of `text` in `style`, from before its first
    /// character to after its last, measured from its start. A failure
    /// measures every stop at the start.
    pub fn caret_stops(&self, text: &str, style: TextStyle) -> Vec<f32> {
        self.device
            .text_core()
            .measure_context()
            .caret_stops(text, style)
    }

    /// The line height of text in `style`, and its baseline from the line's
    /// top: where `draw_text`'s line sits, centred on its bounds' height.
    pub fn text_line(&self, style: TextStyle) -> (f32, f32) {
        self.device.text_core().line_metrics(style)
    }

    /// From where to where, in bar-local DIPs, the clips open let show.
    #[cfg(test)]
    fn seen_rows(&self) -> (f32, f32) {
        let own = self.clips.iter().map(|clip| (clip.top - self.bar_origin.y, clip.bottom - self.bar_origin.y));
        own.fold((f32::MIN, f32::MAX), |seen, clip| (seen.0.max(clip.0), seen.1.min(clip.1)))
    }

    /// Draw `text` in `style`, aligned within `bounds` (bar-local DIPs) and
    /// centred on its height, filled with `color`. Text too long for the bounds
    /// ends in an ellipsis.
    pub fn draw_text(
        &mut self,
        text: &str,
        style: TextStyle,
        bounds: LogicalRect,
        color: Color,
        alignment: TextAlignment,
    ) -> Result<(), Error> {
        #[cfg(test)]
        if super::written_text::note(text, self.measure_text(text, style), bounds, (color, alignment), self.seen_rows()) {
            return Ok(());
        }
        let brush = self.solid_brush(color)?;
        let bounds_size = LogicalSize {
            width: bounds.width().max(0.0),
            height: bounds.height().max(0.0),
        };
        let layout =
            self.device
                .text_core()
                .create_draw_layout(text, style, bounds_size, alignment)?;
        let origin = Vector2 {
            X: self.bar_origin.x + bounds.left,
            Y: self.bar_origin.y + bounds.top,
        };
        // SAFETY: draws the configured layout within the clipped target. Origins
        // stay snapped (no `NO_SNAP`), so glyphs sit on the pixel grid.
        unsafe {
            self.context
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }

    /// Draw `text`, capitals or figures in `style`, with its ink rather than
    /// its line centred in `bounds` (bar-local DIPs): the glyphs' own box
    /// across, and down the height of a capital, so an accent or a tail moves
    /// no letter off its neighbours' baseline. For a count or a letter in a
    /// shape, over which a line's box leaves more room than under it. `bounds`
    /// counts as the shape in it is drawn, on whole pixels, and so does the
    /// letters' height, and the baseline lands on a whole pixel.
    pub fn draw_text_ink_centred(
        &mut self,
        text: &str,
        style: TextStyle,
        bounds: LogicalRect,
        color: Color,
    ) -> Result<(), Error> {
        #[cfg(test)]
        if super::written_text::note(text, self.measure_text(text, style), bounds, (color, TextAlignment::Center), self.seen_rows()) {
            return Ok(());
        }
        let brush = self.solid_brush(color)?;
        let bounds = self.scale.snap_rect(bounds);
        let size = LogicalSize {
            width: bounds.width().max(0.0),
            height: bounds.height().max(0.0),
        };
        let (layout, across) = self.ink_centred_layout(text, style, size)?;
        let (line, baseline) = self.text_line(style);
        let baseline = (size.height - line) / 2.0 + baseline;
        let capital = self.device.text_core().drawn_capital(style, self.scale);
        let on = self.scale.snap((bounds.top + bounds.bottom + capital) / 2.0);
        let origin = Vector2 {
            X: self.bar_origin.x + bounds.left + across,
            Y: self.bar_origin.y + on - baseline,
        };
        // SAFETY: draws the configured layout within the clipped target. The
        // baseline stays snapped (no `NO_SNAP`), on the pixel grid.
        unsafe {
            self.context
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }

    /// `text` in `style` laid out centred in a box of `size`, and how far
    /// across to move that box so its ink is centred too: a digit's sides and
    /// the tracking after a last letter are no part of the ink.
    pub(super) fn ink_centred_layout(&self, text: &str, style: TextStyle, size: LogicalSize) -> Result<(IDWriteTextLayout, f32), Error> {
        let layout = self.device.text_core().create_draw_layout(text, style, size, TextAlignment::Center)?;
        // SAFETY: a valid layout reports its ink overhangs.
        let overhang = unsafe { layout.GetOverhangMetrics() }.map_err(text_error)?;
        Ok((layout, ink_centring_shift((overhang.left, overhang.right))))
    }
}

/// How far across to move a layout box so its ink stands in its middle, the
/// ink reaching `past` each side of the box: less than nothing inside it.
fn ink_centring_shift(past: (f32, f32)) -> f32 {
    (past.0 - past.1) / 2.0
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ink_centring_shift;
    use crate::render::{Color, LogicalRect, RenderDevice, TextStyle};

    #[test]
    fn ink_off_the_middle_moves_across_and_centred_ink_stays_put() {
        // In a box 100 wide: from 10 to 50, from 60 to 90, from 30 to 70.
        assert_eq!(ink_centring_shift((-10.0, -50.0)), 20.0);
        assert_eq!(ink_centring_shift((-60.0, -10.0)), -25.0);
        assert_eq!(ink_centring_shift((-30.0, -30.0)), 0.0);
    }

    /// The bounding box of the inked pixels of `text` drawn centred on ink in
    /// a square of `side` pixels, as (left, top, right, bottom) inclusive.
    fn inked_box(device: &RenderDevice, text: &str, style: TextStyle, side: u32) -> (u32, u32, u32, u32) {
        let white = Color::from_rgb8(255, 255, 255);
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: side as f32, bottom: side as f32 };
        let drawn = device
            .draw_pixels(side, 96, |context| context.draw_text_ink_centred(text, style, bounds, white))
            .expect("drawn");
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for (index, pixel) in drawn.bytes().chunks_exact(4).enumerate() {
            if pixel[3] > 64 {
                let (x, y) = (index as u32 % side, index as u32 / side);
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
        (left, top, right, bottom)
    }

    #[test]
    fn countdown_digits_are_centred_in_their_plate() {
        let device = RenderDevice::new().expect("a render device");
        let side = 220;
        for (text, style) in [("3", TextStyle::Countdown), ("10", TextStyle::CountdownLong)] {
            let (left, top, right, bottom) = inked_box(&device, text, style, side);
            assert!(left < right && top < bottom, "{text} inked");
            let (x, y) = ((left + right + 1) as i32 - side as i32, (top + bottom + 1) as i32 - side as i32);
            assert!(x.abs() <= 2 && y.abs() <= 2, "{text} off centre by {x}, {y} (twice the pixel offset)");
        }
    }
}
