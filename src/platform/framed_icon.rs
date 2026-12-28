//! The shell's framed answer. Above 48 px, for a file whose icon holds nothing
//! larger, the image factory gives the 48 px icon unscaled in the middle of a
//! faint frame along the edges of the size asked. It is told by what only that
//! answer has: the frame, nothing between it and the middle, and a middle that
//! is the 48 px answer itself. Such an icon is replaced by the 48 px one,
//! stretched to the size asked, as every draw expects.

// -- Crate Imports --
use super::image_pixels::ImagePixels;

/// The largest size the shell answers without a frame, and the one asked again.
pub(super) const UNFRAMED_SIDE: u32 = 48;
/// How far into the 48 px icon the comparison starts: the frame of the sizes
/// just above 48 lies over its border.
const BORDER: u32 = 6;
/// The frame is drawn translucent: an edge at least this opaque is the icon's.
const FRAME_ALPHA_LIMIT: u8 = 128;
/// How far a channel may differ between the two answers.
const TOLERANCE: u8 = 2;

/// Whether `image`, larger than 48 px, looks framed: a translucent pixel in
/// the middle of each edge, and nothing between the frame and the middle 48 px.
/// The cheap half of the test, which spares other icons a second extraction.
pub(super) fn looks_framed(image: &ImagePixels) -> bool {
    let side = image.width();
    if side <= UNFRAMED_SIDE || image.height() != side {
        return false;
    }
    let (middle, last) = (side / 2, side - 1);
    let edged = [(middle, 0), (middle, last), (0, middle), (last, middle)]
        .into_iter()
        .all(|(x, y)| (1..FRAME_ALPHA_LIMIT).contains(&pixel(image, x, y)[3]));
    // The frame widens with the size.
    let frame = side / 32 + 2;
    let offset = (side - UNFRAMED_SIDE) / 2;
    let inner = offset..offset + UNFRAMED_SIDE;
    edged
        && (frame..side.saturating_sub(frame)).all(|y| {
            (frame..side.saturating_sub(frame))
                .all(|x| (inner.contains(&x) && inner.contains(&y)) || pixel(image, x, y)[3] == 0)
        })
}

/// Whether `image` is `small`, the 48 px answer, inside the shell's frame. A
/// `small` whose middle is empty leaves nothing to compare, and is not taken.
pub(super) fn is_framed(image: &ImagePixels, small: &ImagePixels) -> bool {
    if !looks_framed(image) || (small.width(), small.height()) != (UNFRAMED_SIDE, UNFRAMED_SIDE) {
        return false;
    }
    let offset = (image.width() - UNFRAMED_SIDE) / 2;
    let core = || (BORDER..UNFRAMED_SIDE - BORDER).flat_map(|y| (BORDER..UNFRAMED_SIDE - BORDER).map(move |x| (x, y)));
    core().any(|(x, y)| pixel(small, x, y)[3] != 0)
        && core().all(|(x, y)| {
            let (large, own) = (pixel(image, x + offset, y + offset), pixel(small, x, y));
            large.iter().zip(own).all(|(large, own)| large.abs_diff(*own) <= TOLERANCE)
        })
}

/// The pixel at `x`, `y`, which lies inside `image`.
fn pixel(image: &ImagePixels, x: u32, y: u32) -> &[u8] {
    let start = (y * image.width() + x) as usize * 4;
    &image.bytes()[start..start + 4]
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
