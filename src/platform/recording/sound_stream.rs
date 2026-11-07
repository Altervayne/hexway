//! The sound beside the video in a recording's file: the writer's second
//! stream, AAC-LC at 48 kHz in stereo, fed 16-bit PCM that the sink writer
//! encodes. The sink is told the AAC type whole, its AudioSpecificConfig
//! included, so the MP4 box describing the track is complete from the
//! start. Each block of sound becomes one sample in plain memory.

// -- Std Imports --
use std::ptr::null_mut;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSample, MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, MF_MT_AAC_PAYLOAD_TYPE,
    MF_MT_ALL_SAMPLES_INDEPENDENT, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_MT_USER_DATA, MFAudioFormat_AAC, MFAudioFormat_PCM, MFCreateMediaType, MFCreateMemoryBuffer,
    MFCreateSample, MFMediaType_Audio,
};

/// The sink writer's stream the sound goes to: the sink's second, after
/// the video.
pub(super) const SOUND_STREAM: u32 = 1;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u32 = 2;
const BITS_PER_SAMPLE: u32 = 16;
/// The AAC rate, in bytes a second: 192 kbit/s, the encoder's highest.
const AAC_BYTES_PER_SECOND: u32 = 24_000;
/// AAC Profile, level 2: AAC-LC up to 48 kHz stereo.
const AAC_PROFILE_LEVEL: u8 = 0x29;

/// The type's own fields, read by the sink and the encoder: rate, channels
/// and sample size.
fn audio_type(subtype: &windows::core::GUID) -> windows::core::Result<IMFMediaType> {
    // SAFETY: a type made here and values set on it.
    unsafe {
        let media_type = MFCreateMediaType()?;
        media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        media_type.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        media_type.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SAMPLE_RATE)?;
        media_type.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS)?;
        media_type.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, BITS_PER_SAMPLE)?;
        Ok(media_type)
    }
}

/// AAC-LC, raw, at 48 kHz in stereo: what the sink writes.
pub(super) fn aac_output_type() -> windows::core::Result<IMFMediaType> {
    let media_type = audio_type(&MFAudioFormat_AAC)?;
    // SAFETY: values set on the type made above.
    unsafe {
        media_type.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, AAC_BYTES_PER_SECOND)?;
        media_type.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
        media_type.SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, u32::from(AAC_PROFILE_LEVEL))?;
        media_type.SetBlob(&MF_MT_USER_DATA, &aac_user_data())?;
    }
    Ok(media_type)
}

/// 16-bit PCM at 48 kHz in stereo: what the writer is handed.
pub(super) fn pcm_input_type() -> windows::core::Result<IMFMediaType> {
    let media_type = audio_type(&MFAudioFormat_PCM)?;
    let block = CHANNELS * BITS_PER_SAMPLE / 8;
    // SAFETY: values set on the type made above.
    unsafe {
        media_type.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, block)?;
        media_type.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, block * SAMPLE_RATE)?;
        media_type.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
    }
    Ok(media_type)
}

/// The AAC type's user data: the end of `HEAACWAVEINFO` past its
/// `WAVEFORMATEX` (raw payload, the profile, no structure kind), then the
/// two-byte AudioSpecificConfig: object type 2 (LC), rate index 3 (48 kHz),
/// two channels.
fn aac_user_data() -> [u8; 14] {
    [0, 0, AAC_PROFILE_LEVEL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x11, 0x90]
}

/// One sample holding `samples`, left then right, at `time` for `length`,
/// in 100-nanosecond units.
pub(super) fn sound_sample(time: i64, length: i64, samples: &[i16]) -> windows::core::Result<IMFSample> {
    let bytes = samples.len() * 2;
    let size = u32::try_from(bytes).map_err(|_| windows::core::Error::empty())?;
    // SAFETY: a buffer made here, locked once for the copy of exactly its
    // length and unlocked before it is handed on.
    unsafe {
        let buffer = MFCreateMemoryBuffer(size)?;
        let mut data = null_mut();
        buffer.Lock(&mut data, None, None)?;
        let target = std::slice::from_raw_parts_mut(data, bytes);
        for (place, sample) in target.chunks_exact_mut(2).zip(samples) {
            place.copy_from_slice(&sample.to_le_bytes());
        }
        buffer.Unlock()?;
        buffer.SetCurrentLength(size)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(time)?;
        sample.SetSampleDuration(length)?;
        Ok(sample)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::aac_user_data;

    #[test]
    fn the_audio_specific_config_says_aac_lc_at_48_khz_in_stereo() {
        let data = aac_user_data();
        let config = u16::from_be_bytes([data[12], data[13]]);
        assert_eq!(config >> 11, 2, "object type: LC");
        assert_eq!((config >> 7) & 0xF, 3, "rate index: 48 kHz");
        assert_eq!((config >> 3) & 0xF, 2, "channels: two");
        assert_eq!(&data[..2], &[0, 0], "raw payload");
    }
}
