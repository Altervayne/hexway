//! What the sink writer is told it takes and gives. The input is top-down
//! BGRA at the captured area's size, full range; the output is H.264 at the
//! encoded size, progressive, tagged BT.709 with limited range, with an
//! average bit rate the encoder's quality control works around. A different
//! input and output size asks the sink writer to scale.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
    MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_MT_TRANSFER_FUNCTION, MF_MT_VIDEO_NOMINAL_RANGE,
    MF_MT_VIDEO_PRIMARIES, MF_MT_YUV_MATRIX, MFCreateMediaType, MFMediaType_Video, MFNominalRange_0_255,
    MFNominalRange_16_235, MFVideoFormat_ARGB32, MFVideoFormat_H264, MFVideoInterlace_Progressive,
    MFVideoPrimaries_BT709, MFVideoTransFunc_709, MFVideoTransferMatrix_BT709,
};
use windows::core::GUID;

/// The average rate the encoder is told, in tenths of a bit per pixel per
/// frame: quality control spends more on a busy screen and less on a still one.
const BITS_PER_PIXEL_TENTHS: u128 = 1;

/// The sizes and rate a writer is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WriterFormat {
    pub(super) input: (u32, u32),
    pub(super) output: (u32, u32),
    pub(super) frame_rate: u32,
    /// Ask the sink writer for a hardware encoder.
    pub(super) hardware: bool,
    /// Give the file a sound stream beside the video.
    pub(super) sound: bool,
}

/// Two 32-bit values packed as Media Foundation stores sizes and ratios.
fn packed(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// A progressive video type of `subtype` at `size` and `frame_rate`.
fn video_type(subtype: &GUID, (width, height): (u32, u32), frame_rate: u32) -> windows::core::Result<IMFMediaType> {
    // SAFETY: a type made here and values set on it.
    unsafe {
        let media_type = MFCreateMediaType()?;
        media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        media_type.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        media_type.SetUINT64(&MF_MT_FRAME_SIZE, packed(width, height))?;
        media_type.SetUINT64(&MF_MT_FRAME_RATE, packed(frame_rate, 1))?;
        media_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, packed(1, 1))?;
        media_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        media_type.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        Ok(media_type)
    }
}

/// H.264 at the encoded size, tagged BT.709 with limited range.
pub(super) fn output_type(format: WriterFormat) -> windows::core::Result<IMFMediaType> {
    let media_type = video_type(&MFVideoFormat_H264, format.output, format.frame_rate)?;
    let (width, height) = format.output;
    // SAFETY: values set on the type made above.
    unsafe {
        media_type.SetUINT32(&MF_MT_AVG_BITRATE, average_bitrate(width, height, format.frame_rate))?;
        media_type.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        media_type.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        media_type.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
    }
    Ok(media_type)
}

/// Top-down BGRA at the captured area's size, full range.
pub(super) fn input_type(format: WriterFormat) -> windows::core::Result<IMFMediaType> {
    let media_type = video_type(&MFVideoFormat_ARGB32, format.input, format.frame_rate)?;
    // SAFETY: values set on the type made above; a positive stride is
    // top-down, as a texture is.
    unsafe {
        media_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, format.input.0 * 4)?;
        media_type.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as u32)?;
    }
    Ok(media_type)
}

/// The average bit rate told the encoder for frames of `width` by `height`.
fn average_bitrate(width: u32, height: u32, frame_rate: u32) -> u32 {
    let bits = u128::from(width) * u128::from(height) * u128::from(frame_rate) * BITS_PER_PIXEL_TENTHS / 10;
    bits.min(u128::from(u32::MAX)) as u32
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{average_bitrate, packed};

    #[test]
    fn sizes_and_ratios_pack_high_then_low() {
        assert_eq!(packed(1920, 1080), (1920u64 << 32) | 1080);
        assert_eq!(packed(30, 1), 0x0000_001E_0000_0001);
    }

    #[test]
    fn the_bit_rate_grows_with_the_frame_and_never_overflows() {
        assert_eq!(average_bitrate(1920, 1080, 30), 6_220_800);
        assert!(average_bitrate(3840, 2160, 30) > average_bitrate(1920, 1080, 30));
        assert_eq!(average_bitrate(u32::MAX, u32::MAX, 30), u32::MAX);
    }
}
