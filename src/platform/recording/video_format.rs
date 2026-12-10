//! What the sink writer is told it takes and gives, and how its encoder
//! spends its bits. The input is top-down BGRA at the frames' size, full
//! range; the output is H.264 at the encoded size, progressive, tagged
//! BT.709 with limited range, with an average bit rate the encoder's rate
//! control works around and, when named, a profile. A different input and
//! output size asks the sink writer to scale. A recording asks for quality
//! control at level 60 around a tenth of a bit per pixel per frame, with a
//! keyframe every two seconds, and leaves the rest to the encoder; an export
//! names each setting.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
    MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_MT_TRANSFER_FUNCTION,
    MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_VIDEO_PRIMARIES, MF_MT_YUV_MATRIX, MFCreateMediaType, MFMediaType_Video,
    MFNominalRange_0_255, MFNominalRange_16_235, MFVideoFormat_ARGB32, MFVideoFormat_H264, MFVideoInterlace_Progressive,
    MFVideoPrimaries_BT709, MFVideoTransFunc_709, MFVideoTransferMatrix_BT709, eAVEncCommonRateControlMode_Quality,
};
use windows::core::GUID;

/// The average rate a recording tells the encoder, in tenths of a bit per
/// pixel per frame: quality control spends more on a busy screen and less on
/// a still one.
const BITS_PER_PIXEL_TENTHS: u128 = 1;

/// The quality level a recording asks. The hardware encoder's own 70 spent a
/// fifth more on a busy screen and a third more on a still one, for a picture
/// the owner could not tell apart (the size trial of 2026-12-10).
const RECORDING_QUALITY: u32 = 60;

/// Seconds from one keyframe of a recording to the next: half the keyframes
/// of the encoder's own second, while a jump in the editor still decodes at
/// most two seconds of frames.
const RECORDING_KEYFRAME_SECONDS: u32 = 2;

/// How the encoder spends its bits. A setting left as none stays the
/// encoder's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) struct EncoderSettings {
    /// The average rate the output declares, in bits a second.
    pub(in crate::platform) target_bits: u32,
    /// The rate control, as `eAVEncCommonRateControlMode`.
    pub(in crate::platform) rate_mode: Option<u32>,
    /// The quality level, 0 to 100, under quality control.
    pub(in crate::platform) quality: Option<u32>,
    /// The target is also the encoder's highest rate.
    pub(in crate::platform) ceiling: bool,
    /// The H.264 profile, as `eAVEncH264VProfile`.
    pub(in crate::platform) profile: Option<u32>,
    /// B-frames between the reference frames.
    pub(in crate::platform) b_frames: Option<u32>,
    /// Frames from one keyframe to the next.
    pub(in crate::platform) gop: Option<u32>,
    /// An encoder that refuses `b_frames` refuses the writer, rather than
    /// keep its own count.
    pub(in crate::platform) b_frames_required: bool,
}

impl EncoderSettings {
    /// What a recording of frames `output` large at `frame_rate` asks: quality
    /// control at the recording level around the recorder's average rate, a
    /// keyframe every two seconds, the rest the encoder's.
    pub(super) fn recording((width, height): (u32, u32), frame_rate: u32) -> EncoderSettings {
        EncoderSettings {
            target_bits: average_bitrate(width, height, frame_rate),
            rate_mode: Some(eAVEncCommonRateControlMode_Quality.0 as u32),
            quality: Some(RECORDING_QUALITY),
            ceiling: false,
            profile: None,
            b_frames: None,
            gop: Some(frame_rate.saturating_mul(RECORDING_KEYFRAME_SECONDS)),
            b_frames_required: false,
        }
    }
}

/// The sizes and rate a writer is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) struct WriterFormat {
    pub(in crate::platform) input: (u32, u32),
    pub(in crate::platform) output: (u32, u32),
    pub(in crate::platform) frame_rate: u32,
    /// Ask the sink writer for a hardware encoder.
    pub(in crate::platform) hardware: bool,
    /// Give the file a sound stream beside the video.
    pub(in crate::platform) sound: bool,
    pub(in crate::platform) encoder: EncoderSettings,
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
    // SAFETY: values set on the type made above.
    unsafe {
        media_type.SetUINT32(&MF_MT_AVG_BITRATE, format.encoder.target_bits)?;
        media_type.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        media_type.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        media_type.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        if let Some(profile) = format.encoder.profile {
            media_type.SetUINT32(&MF_MT_MPEG2_PROFILE, profile)?;
        }
    }
    Ok(media_type)
}

/// Top-down BGRA at the frames' size, full range.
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

/// The average bit rate told the encoder for frames of `width` by `height`:
/// what a recording of that size aims at.
pub fn average_bitrate(width: u32, height: u32, frame_rate: u32) -> u32 {
    let bits = u128::from(width) * u128::from(height) * u128::from(frame_rate) * BITS_PER_PIXEL_TENTHS / 10;
    bits.min(u128::from(u32::MAX)) as u32
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EncoderSettings, average_bitrate, packed};
    use windows::Win32::Media::MediaFoundation::eAVEncCommonRateControlMode_Quality;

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

    #[test]
    fn a_recording_asks_for_quality_60_and_a_keyframe_every_two_seconds_and_nothing_else() {
        let settings = EncoderSettings::recording((1920, 1080), 30);
        assert_eq!(settings.target_bits, 6_220_800);
        assert_eq!(settings.rate_mode, Some(eAVEncCommonRateControlMode_Quality.0 as u32));
        assert_eq!((settings.quality, settings.gop), (Some(60), Some(60)));
        assert_eq!((settings.ceiling, settings.profile, settings.b_frames, settings.b_frames_required), (false, None, None, false));
        assert_eq!(EncoderSettings::recording((1920, 1080), 60).gop, Some(120), "the spacing is seconds, not frames");
    }
}
