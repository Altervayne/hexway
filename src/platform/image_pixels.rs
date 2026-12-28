//! Pixels as `render` takes them: top-down rows of premultiplied BGRA, four
//! bytes a pixel, at an exact size. What the shell hands back is tested rather
//! than trusted: a buffer with no alpha at all is opaque, a buffer with any
//! colour above its alpha is straight alpha and is premultiplied, and anything
//! else is already premultiplied. The bytes never change once made, so a
//! clone shares them: a worker reads a frozen screen without a copy of it.

// -- Std Imports --
use std::sync::Arc;

// ################
// # Image pixels #
// ################

/// An image's pixels: `width` by `height`, premultiplied BGRA, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePixels {
    width: u32,
    height: u32,
    bytes: Arc<Vec<u8>>,
}

impl ImagePixels {
    /// Pixels from premultiplied BGRA bytes, or `None` when the length is not
    /// four bytes for every pixel.
    pub fn new(width: u32, height: u32, bytes: Vec<u8>) -> Option<ImagePixels> {
        let expected = width as usize * height as usize * 4;
        (bytes.len() == expected && width > 0 && height > 0).then(|| ImagePixels {
            width,
            height,
            bytes: Arc::new(bytes),
        })
    }

    /// The image stretched to `side` square, each pixel weighed between the
    /// four of this one around it.
    pub(super) fn stretched(&self, side: u32) -> Option<ImagePixels> {
        let place = |at: u32, from: u32| {
            let source = ((at as f32 + 0.5) * from as f32 / side as f32 - 0.5).clamp(0.0, (from - 1) as f32);
            (source as u32, (source as u32 + 1).min(from - 1), source.fract())
        };
        let mut bytes = Vec::with_capacity(side as usize * side as usize * 4);
        for y in 0..side {
            let (top, bottom, down) = place(y, self.height);
            for x in 0..side {
                let (left, right, along) = place(x, self.width);
                for channel in 0..4 {
                    let at = |x: u32, y: u32| f32::from(self.bytes[(y * self.width + x) as usize * 4 + channel]);
                    let upper = at(left, top) + (at(right, top) - at(left, top)) * along;
                    let lower = at(left, bottom) + (at(right, bottom) - at(left, bottom)) * along;
                    bytes.push((upper + (lower - upper) * down).round() as u8);
                }
            }
        }
        ImagePixels::new(side, side, bytes)
    }

    /// As `new`, from BGRA bytes whatever alpha they carry.
    pub fn from_bgra(width: u32, height: u32, mut bytes: Vec<u8>) -> Option<ImagePixels> {
        to_premultiplied(&mut bytes);
        ImagePixels::new(width, height, bytes)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// The bytes alone, so a frame of the screen tools holds the pixels as they
/// were grabbed.
impl AsRef<[u8]> for ImagePixels {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

// #########
// # Alpha #
// #########

/// How a BGRA buffer's alpha reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AlphaKind {
    /// Every alpha byte is zero: an image with no alpha channel.
    Absent,
    /// Some colour byte is above its alpha: straight alpha.
    Straight,
    Premultiplied,
}

/// How `bytes`, BGRA, carry their alpha.
pub(super) fn classify_alpha(bytes: &[u8]) -> AlphaKind {
    let mut any_alpha = false;
    let mut straight = false;
    for pixel in bytes.chunks_exact(4) {
        let alpha = pixel[3];
        any_alpha |= alpha != 0;
        straight |= pixel[..3].iter().any(|channel| *channel > alpha);
    }
    match (any_alpha, straight) {
        (false, _) => AlphaKind::Absent,
        (true, true) => AlphaKind::Straight,
        (true, false) => AlphaKind::Premultiplied,
    }
}

/// Bring BGRA bytes to premultiplied alpha, whatever they carried.
pub(super) fn to_premultiplied(bytes: &mut [u8]) {
    match classify_alpha(bytes) {
        AlphaKind::Absent => {
            for pixel in bytes.chunks_exact_mut(4) {
                pixel[3] = 255;
            }
        }
        AlphaKind::Straight => {
            for pixel in bytes.chunks_exact_mut(4) {
                let alpha = u16::from(pixel[3]);
                for channel in &mut pixel[..3] {
                    *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
                }
            }
        }
        AlphaKind::Premultiplied => {}
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AlphaKind, ImagePixels, classify_alpha, to_premultiplied};

    #[test]
    fn the_buffer_length_must_be_four_bytes_a_pixel() {
        assert!(ImagePixels::new(2, 2, vec![0; 16]).is_some());
        assert!(ImagePixels::new(2, 2, vec![0; 15]).is_none());
        assert!(ImagePixels::new(0, 0, Vec::new()).is_none());
    }

    #[test]
    fn a_stretched_image_fills_the_size_asked_and_keeps_its_corners() {
        let small = ImagePixels::new(2, 2, [[0; 4], [80; 4], [160; 4], [240; 4]].concat()).expect("an image");
        let large = small.stretched(5).expect("stretched");
        assert_eq!((large.width(), large.height()), (5, 5));
        let at = |x: usize, y: usize| large.bytes()[(y * 5 + x) * 4];
        assert_eq!([at(0, 0), at(4, 0), at(0, 4), at(4, 4), at(2, 2)], [0, 80, 160, 240, 120]);
    }

    #[test]
    fn alpha_is_told_apart_on_hand_built_buffers() {
        assert_eq!(
            classify_alpha(&[10, 20, 30, 0, 40, 50, 60, 0]),
            AlphaKind::Absent
        );
        assert_eq!(
            classify_alpha(&[200, 0, 0, 128, 0, 0, 0, 0]),
            AlphaKind::Straight
        );
        assert_eq!(
            classify_alpha(&[64, 32, 0, 128, 0, 0, 0, 0]),
            AlphaKind::Premultiplied
        );
        // A mixed buffer with one straight pixel is straight.
        assert_eq!(
            classify_alpha(&[10, 10, 10, 255, 90, 0, 0, 40]),
            AlphaKind::Straight
        );
    }

    #[test]
    fn every_kind_ends_premultiplied() {
        let mut absent = vec![10, 20, 30, 0];
        to_premultiplied(&mut absent);
        assert_eq!(absent, [10, 20, 30, 255]);
        let mut straight = vec![255, 128, 0, 128];
        to_premultiplied(&mut straight);
        assert_eq!(straight, [128, 64, 0, 128]);
        let mut premultiplied = vec![64, 32, 0, 128];
        to_premultiplied(&mut premultiplied);
        assert_eq!(premultiplied, [64, 32, 0, 128]);
    }
}
