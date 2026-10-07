//! What a picture may be and how it fits, as pure rules: the caps a picked
//! file must pass before a pixel is decoded, the size a stored picture
//! shrinks to, and the part of a picture a box shows when covered or the size
//! it takes when contained.

/// The largest file a picture may come from.
pub(super) const MAXIMUM_IMPORT_BYTES: u64 = 20 * 1024 * 1024;
/// The largest side a picture may declare.
pub(super) const MAXIMUM_SIDE: u32 = 8192;

// ############
// # Requests #
// ############

/// Why a picture was not taken or shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureRefusal {
    TooLarge,
    /// The file holds nothing.
    Empty,
    TooManyPixels,
    /// The format needs a codec Windows does not have installed.
    NeedsCodec,
    Unreadable,
}

/// How a picture fits the box it is decoded for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PictureFit {
    /// Fills the box, centred on a focal point (fractions across and down) at
    /// a zoom of 1 or more; what falls outside is cut.
    Cover { focus: (f32, f32), zoom: f32 },
    /// The whole picture inside the box, its shape kept.
    Contain,
}

// ##############
// # Pure rules #
// ##############

/// Whether a picture of `file_bytes` declaring `width` by `height` may be
/// imported.
pub(super) fn check_import_caps(
    file_bytes: u64,
    width: u32,
    height: u32,
) -> Result<(), PictureRefusal> {
    if file_bytes == 0 {
        return Err(PictureRefusal::Empty);
    }
    if file_bytes > MAXIMUM_IMPORT_BYTES {
        return Err(PictureRefusal::TooLarge);
    }
    if width == 0 || height == 0 {
        return Err(PictureRefusal::Unreadable);
    }
    if width > MAXIMUM_SIDE || height > MAXIMUM_SIDE {
        return Err(PictureRefusal::TooManyPixels);
    }
    Ok(())
}

/// The size a picture is stored at: its own, shrunk to `longest_side` on its
/// longer side, never enlarged.
pub(super) fn import_size(width: u32, height: u32, longest_side: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= longest_side {
        return (width, height);
    }
    let scale = f64::from(longest_side) / f64::from(longest);
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(width), fit(height))
}

/// The part of a `width` by `height` picture a `box_width` by `box_height`
/// box shows when covered around `focus` at `zoom`, in source pixels:
/// left, top, width, height, always inside the picture.
pub(super) fn cover_crop(
    (width, height): (u32, u32),
    (box_width, box_height): (u32, u32),
    focus: (f32, f32),
    zoom: f32,
) -> (u32, u32, u32, u32) {
    let scale =
        (box_width as f32 / width as f32).max(box_height as f32 / height as f32) * zoom.max(1.0);
    let shown_width = (box_width as f32 / scale).min(width as f32).max(1.0);
    let shown_height = (box_height as f32 / scale).min(height as f32).max(1.0);
    let left = (focus.0.clamp(0.0, 1.0) * width as f32 - shown_width / 2.0)
        .clamp(0.0, width as f32 - shown_width);
    let top = (focus.1.clamp(0.0, 1.0) * height as f32 - shown_height / 2.0)
        .clamp(0.0, height as f32 - shown_height);
    let left = left.round() as u32;
    let top = top.round() as u32;
    let shown_width = (shown_width.round() as u32).clamp(1, width - left.min(width - 1));
    let shown_height = (shown_height.round() as u32).clamp(1, height - top.min(height - 1));
    (left, top, shown_width, shown_height)
}

/// The size a `width` by `height` picture takes inside a box, its shape kept.
pub(super) fn contain_size(
    (width, height): (u32, u32),
    (box_width, box_height): (u32, u32),
) -> (u32, u32) {
    let scale = (box_width as f32 / width as f32).min(box_height as f32 / height as f32);
    let fit = |side: u32| ((side as f32 * scale).round() as u32).max(1);
    (fit(width).min(box_width), fit(height).min(box_height))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PictureRefusal, check_import_caps, contain_size, cover_crop, import_size};

    #[test]
    fn the_caps_hold_before_any_pixel_is_read() {
        let megabyte = 1024 * 1024;
        assert_eq!(check_import_caps(megabyte, 512, 512), Ok(()));
        assert_eq!(check_import_caps(20 * megabyte, 8192, 8192), Ok(()));
        assert_eq!(
            check_import_caps(20 * megabyte + 1, 16, 16),
            Err(PictureRefusal::TooLarge)
        );
        assert_eq!(
            check_import_caps(50 * 1024, 30_000, 30_000),
            Err(PictureRefusal::TooManyPixels)
        );
        assert_eq!(
            check_import_caps(1024, 8193, 10),
            Err(PictureRefusal::TooManyPixels)
        );
        assert_eq!(
            check_import_caps(1024, 0, 10),
            Err(PictureRefusal::Unreadable)
        );
    }

    #[test]
    fn a_stored_picture_shrinks_to_its_longest_side_and_never_grows() {
        assert_eq!(import_size(4000, 3000, 512), (512, 384));
        assert_eq!(import_size(3000, 4000, 1024), (768, 1024));
        assert_eq!(import_size(200, 100, 512), (200, 100));
        assert_eq!(import_size(10_000, 1, 512), (512, 1));
    }

    #[test]
    fn a_cover_crop_stays_inside_the_picture_and_keeps_the_box_shape() {
        // A wide picture in a square box shows its middle square.
        assert_eq!(
            cover_crop((400, 200), (88, 88), (0.5, 0.5), 1.0),
            (100, 0, 200, 200)
        );
        // A focal point at the edge never pushes the window outside.
        assert_eq!(
            cover_crop((400, 200), (88, 88), (0.0, 0.5), 1.0),
            (0, 0, 200, 200)
        );
        assert_eq!(
            cover_crop((400, 200), (88, 88), (1.0, 0.5), 1.0),
            (200, 0, 200, 200)
        );
        // Zoom two shows half as much, around the focal point.
        assert_eq!(
            cover_crop((400, 200), (88, 88), (0.5, 0.5), 2.0),
            (150, 50, 100, 100)
        );
        for (focus, zoom) in [((0.1, 0.9), 4.0), ((1.0, 1.0), 1.0), ((0.3, 0.0), 2.5)] {
            let (left, top, width, height) = cover_crop((37, 1001), (184, 88), focus, zoom);
            assert!(left + width <= 37 && top + height <= 1001);
            assert!(width >= 1 && height >= 1);
        }
    }

    #[test]
    fn a_contained_picture_fits_its_box() {
        assert_eq!(contain_size((400, 200), (32, 32)), (32, 16));
        assert_eq!(contain_size((100, 400), (376, 188)), (47, 188));
        assert_eq!(contain_size((16, 16), (32, 32)), (32, 32));
    }

    #[test]
    fn an_empty_file_is_refused_as_empty() {
        assert_eq!(check_import_caps(0, 0, 0), Err(PictureRefusal::Empty));
    }
}
