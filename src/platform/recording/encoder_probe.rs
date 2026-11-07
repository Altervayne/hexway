//! Which H.264 encoders this machine has: a hardware one on a graphics
//! adapter, the software one Windows ships, or none, as on Windows N
//! editions without the Media Feature Pack. The probe only lists them; the
//! sink writer's start is what proves one takes a given frame size.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, MFMediaType_Video, MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG, MFT_ENUM_FLAG_HARDWARE,
    MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO, MFTEnumEx, MFVideoFormat_H264,
};
use windows::Win32::System::Com::CoTaskMemFree;

// -- Crate Imports --
use super::media_foundation::MediaFoundation;
use super::{RecordingFailure, RecordingStep, failed_at};

/// The H.264 encoders found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncoderProbe {
    pub hardware: bool,
    pub software: bool,
}

/// List the H.264 encoders. Runs Media Foundation for the call.
pub fn probe_video_encoders() -> Result<EncoderProbe, RecordingFailure> {
    let _media = MediaFoundation::start()?;
    let hardware = encoder_count(MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER)? > 0;
    let software = encoder_count(MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER)? > 0;
    Ok(EncoderProbe { hardware, software })
}

/// How many video encoders of the kind `flags` name give H.264.
fn encoder_count(flags: MFT_ENUM_FLAG) -> Result<u32, RecordingFailure> {
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: the output type outlives the call, which fills the two
    // out-params with an array it allocates and its length.
    unsafe { MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, flags, None, Some(&output), &mut activates, &mut count) }
        .map_err(failed_at(RecordingStep::EncoderProbe))?;
    if !activates.is_null() {
        for index in 0..count as usize {
            // SAFETY: each of the `count` entries is an owned reference,
            // read once and released here.
            drop(unsafe { std::ptr::read(activates.add(index)) });
        }
        // SAFETY: the array the call allocated, freed once.
        unsafe { CoTaskMemFree(Some(activates as *const core::ffi::c_void)) };
    }
    Ok(count)
}
