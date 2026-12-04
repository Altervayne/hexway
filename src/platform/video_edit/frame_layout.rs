//! How a decoded frame lies in its buffer, and which part of it is the
//! picture. A decoder pads its frames to whole macroblocks (1920 x 1088 for
//! a 1914 x 1074 picture); the media type names the picture's part as its
//! minimum display aperture, else its geometric aperture, and only an
//! aperture lying inside the frame counts, else the whole frame is picture.
//! Rows are taken as the buffer lays them out: a 2D buffer's own pitch, read
//! only once every row is found inside the buffer's own span, else the
//! type's default stride, else packed rows, a negative pitch being
//! bottom-up. A frame of no size, or past 16384 pixels a side, is refused
//! before anything is allocated.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer2, IMFMediaType, IMFSample, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_GEOMETRIC_APERTURE,
    MF_MT_MINIMUM_DISPLAY_APERTURE, MF2DBuffer_LockFlags_Read,
};
use windows::core::Interface;

/// The longest side a frame may have: the largest texture Direct3D 11
/// makes, and so the largest frame a recording of ours holds.
const MOST_SIDE: u32 = 16_384;

/// The part of a frame that is picture: left, top, width and height, in
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) struct PictureArea {
    pub(in crate::platform) left: u32,
    pub(in crate::platform) top: u32,
    pub(in crate::platform) width: u32,
    pub(in crate::platform) height: u32,
}

impl PictureArea {
    /// The whole of a frame of `size`.
    pub(in crate::platform) fn whole((width, height): (u32, u32)) -> PictureArea {
        PictureArea { left: 0, top: 0, width, height }
    }
}

/// How a decoded frame is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) struct FrameLayout {
    /// The decoded size, padding included.
    pub(in crate::platform) size: (u32, u32),
    /// The type's default stride, when it names one.
    pub(in crate::platform) stride: Option<i32>,
    pub(in crate::platform) picture: PictureArea,
}

/// How the frames of `media_type` are laid out. A size of nothing, or past
/// the largest side, is refused with an error that carries no code.
pub(in crate::platform) fn frame_layout(media_type: &IMFMediaType) -> windows::core::Result<FrameLayout> {
    // SAFETY: values read from a type this thread holds; each aperture is
    // copied into a local buffer of its exact size.
    unsafe {
        let packed = media_type.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let size = ((packed >> 32) as u32, packed as u32);
        if !(1..=MOST_SIDE).contains(&size.0) || !(1..=MOST_SIDE).contains(&size.1) {
            return Err(windows::core::Error::empty());
        }
        let stride = media_type.GetUINT32(&MF_MT_DEFAULT_STRIDE).ok().map(|stride| stride as i32);
        let mut picture = PictureArea::whole(size);
        for key in [MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_GEOMETRIC_APERTURE] {
            let mut aperture = [0u8; 16];
            let named = media_type.GetBlob(&key, &mut aperture, None).is_ok();
            if let Some(area) = named.then(|| aperture_area(size, &aperture)).flatten() {
                picture = area;
                break;
            }
        }
        Ok(FrameLayout { size, stride, picture })
    }
}

/// The rows of `sample`'s frame laid out as `layout` says, its picture
/// alone, top row first and opaque. A buffer that does not hold them is
/// refused with an error that carries no code.
pub(in crate::platform) fn frame_rows(sample: &IMFSample, layout: FrameLayout) -> windows::core::Result<Vec<u8>> {
    let FrameLayout { size, stride, picture } = layout;
    // At most `MOST_SIDE` a side (`frame_layout`), so this fits.
    let packed_row = (size.0 * 4) as i32;
    // SAFETY: the buffer is locked while its bytes are read and unlocked
    // after. A 2D buffer is locked with `Lock2DSize`, which names the
    // buffer's own start and length, and the rows are read only once
    // `rows_in_buffer` found every one of them inside that span; a
    // contiguous buffer is read within the start and length its lock
    // gives. `opaque_rows` reads no byte past the slice it is handed.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        if let Ok(two_dimensional) = buffer.cast::<IMF2DBuffer2>() {
            let (mut first_row, mut pitch) = (std::ptr::null_mut::<u8>(), 0i32);
            let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
            two_dimensional.Lock2DSize(
                MF2DBuffer_LockFlags_Read,
                &raw mut first_row,
                &raw mut pitch,
                &raw mut start,
                &raw mut length,
            )?;
            let placed = rows_in_buffer((start as usize, length as usize), first_row as usize, pitch, size.1, packed_row as usize);
            let read = placed.and_then(|(offset, span)| {
                opaque_rows(std::slice::from_raw_parts(start.add(offset), span), pitch, size.1, picture)
            });
            let _ = two_dimensional.Unlock2D();
            return read.ok_or_else(windows::core::Error::empty);
        }
        let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
        buffer.Lock(&raw mut start, None, Some(&raw mut length))?;
        let read = opaque_rows(std::slice::from_raw_parts(start, length as usize), stride.unwrap_or(packed_row), size.1, picture);
        let _ = buffer.Unlock();
        read.ok_or_else(windows::core::Error::empty)
    }
}

/// The area an `MFVideoArea` names in a frame of `size`: two offsets, each
/// a 16-bit fraction then a 16-bit whole, then the 32-bit width and height,
/// little-endian. None when it does not lie inside the frame.
fn aperture_area((width, height): (u32, u32), aperture: &[u8; 16]) -> Option<PictureArea> {
    let short = |at: usize| i16::from_le_bytes([aperture[at], aperture[at + 1]]);
    let long = |at: usize| i32::from_le_bytes([aperture[at], aperture[at + 1], aperture[at + 2], aperture[at + 3]]);
    let (left, top, shown_width, shown_height) = (short(2), short(6), long(8), long(12));
    let fits =
        |offset: i16, side: i32, frame: u32| offset >= 0 && side > 0 && i64::from(offset) + i64::from(side) <= i64::from(frame);
    let area = PictureArea { left: left as u32, top: top as u32, width: shown_width as u32, height: shown_height as u32 };
    (fits(left, shown_width, width) && fits(top, shown_height, height)).then_some(area)
}

/// Where the rows of a frame `rows` tall lie in a buffer at `start` of
/// `length` bytes (`buffer`), its top row at `first_row` and its rows
/// `pitch` bytes apart (negative: bottom-up), each `row_bytes` long: the
/// offset of their lowest byte from `start`, and their span. `None` when
/// any byte of them falls outside the buffer.
fn rows_in_buffer((start, length): (usize, usize), first_row: usize, pitch: i32, rows: u32, row_bytes: usize) -> Option<(usize, usize)> {
    let step = pitch.unsigned_abs() as usize;
    let below = step.checked_mul(rows.checked_sub(1)? as usize)?;
    let lowest = if pitch < 0 { first_row.checked_sub(below)? } else { first_row };
    let span = below.checked_add(row_bytes)?;
    let offset = lowest.checked_sub(start)?;
    (offset.checked_add(span)? <= length).then_some((offset, span))
}

/// The rows of `area` from a frame `frame_height` rows tall held in `block`,
/// whose first byte is its lowest address and whose rows are `pitch` bytes
/// apart, top row first when the pitch is positive, last when it is
/// negative: top row first, every pixel's alpha 255. `None` when the block
/// does not hold them.
fn opaque_rows(block: &[u8], pitch: i32, frame_height: u32, area: PictureArea) -> Option<Vec<u8>> {
    let step = pitch.unsigned_abs() as usize;
    let (left, row_bytes) = (area.left as usize * 4, area.width as usize * 4);
    if step < left + row_bytes || area.top + area.height > frame_height || frame_height == 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(row_bytes * area.height as usize);
    for row in area.top..area.top + area.height {
        let line = if pitch < 0 { frame_height - 1 - row } else { row } as usize;
        let start = line * step + left;
        rows.extend_from_slice(block.get(start..start + row_bytes)?);
    }
    for pixel in rows.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some(rows)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PictureArea, aperture_area, opaque_rows, rows_in_buffer};

    const WHOLE: PictureArea = PictureArea { left: 0, top: 0, width: 2, height: 2 };

    /// An `MFVideoArea` at whole offsets `left` and `top`, `width` by
    /// `height`.
    fn aperture(left: i16, top: i16, width: i32, height: i32) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[2..4].copy_from_slice(&left.to_le_bytes());
        bytes[6..8].copy_from_slice(&top.to_le_bytes());
        bytes[8..12].copy_from_slice(&width.to_le_bytes());
        bytes[12..16].copy_from_slice(&height.to_le_bytes());
        bytes
    }

    /// A 2 x 2 frame, each pixel's blue byte naming it (row * 10 + column),
    /// its fourth byte 0, rows `pitch` bytes apart in memory order.
    fn block(pitch: usize, memory_rows: [[u8; 2]; 2]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for row in memory_rows {
            for pixel in row {
                bytes.extend([pixel, 0, 0, 0]);
            }
            bytes.resize(bytes.len() + pitch - 8, 0xEE);
        }
        bytes
    }

    #[test]
    fn rows_are_read_only_when_every_one_lies_inside_the_buffer() {
        // A 4-row frame of 8-byte rows, 12 bytes apart, in a 44-byte buffer at 1000.
        let buffer = (1000, 44);
        assert_eq!(rows_in_buffer(buffer, 1000, 12, 4, 8), Some((0, 44)), "top-down, exactly filling it");
        assert_eq!(rows_in_buffer(buffer, 1036, -12, 4, 8), Some((0, 44)), "bottom-up: the top row is the highest");
        assert_eq!(rows_in_buffer(buffer, 1004, 12, 4, 8), None, "the last row runs past the end");
        assert_eq!(rows_in_buffer(buffer, 1030, -12, 4, 8), None, "the bottom row starts before the buffer");
        assert_eq!(rows_in_buffer(buffer, 1000, 12, 0, 8), None, "no rows");
        assert_eq!(rows_in_buffer((0, usize::MAX), usize::MAX - 4, 12, 2, 8), None, "an end past the address space");
    }

    #[test]
    fn rows_are_read_top_first_by_their_pitch_and_made_opaque() {
        let top_down = block(12, [[0, 1], [10, 11]]);
        assert_eq!(opaque_rows(&top_down, 12, 2, WHOLE), Some(vec![0, 0, 0, 255, 1, 0, 0, 255, 10, 0, 0, 255, 11, 0, 0, 255]));
        let bottom_up = block(8, [[10, 11], [0, 1]]);
        assert_eq!(opaque_rows(&bottom_up, -8, 2, WHOLE), opaque_rows(&top_down, 12, 2, WHOLE), "a negative pitch is bottom-up");
        let corner = PictureArea { left: 1, top: 1, width: 1, height: 1 };
        assert_eq!(opaque_rows(&top_down, 12, 2, corner), Some(vec![11, 0, 0, 255]), "only the picture");
        assert_eq!(opaque_rows(&bottom_up, -8, 2, corner), Some(vec![11, 0, 0, 255]));
        assert_eq!(opaque_rows(&top_down[..18], 12, 2, WHOLE), None, "a short block holds no frame");
        assert_eq!(opaque_rows(&top_down, 4, 2, WHOLE), None, "a pitch shorter than a row");
    }

    #[test]
    fn a_padded_frame_keeps_only_its_picture() {
        let area = aperture_area((1920, 1088), &aperture(0, 0, 1914, 1074));
        assert_eq!(area, Some(PictureArea { left: 0, top: 0, width: 1914, height: 1074 }));
        let offset = aperture_area((1920, 1088), &aperture(2, 4, 1916, 1080));
        assert_eq!(offset, Some(PictureArea { left: 2, top: 4, width: 1916, height: 1080 }));
    }

    #[test]
    fn an_aperture_outside_the_frame_names_nothing() {
        assert_eq!(aperture_area((1920, 1088), &aperture(8, 0, 1914, 1074)), None, "past the right edge");
        assert_eq!(aperture_area((1920, 1088), &aperture(0, 0, 1920, 1100)), None, "past the bottom");
        assert_eq!(aperture_area((1920, 1088), &aperture(-2, 0, 1914, 1074)), None, "a negative offset");
        assert_eq!(aperture_area((1920, 1088), &aperture(0, 0, 0, 1074)), None, "no width");
    }
}
