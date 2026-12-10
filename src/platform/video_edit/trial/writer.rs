//! The trials' sink writer: H.264 into an MP4 file in the scratch folder, on
//! the shared device manager, its encoder set by a `Variant`. The settings
//! go to the encoder as the writer's encoding parameters, and the profile
//! on the output type; a writer whose encoder refuses either is made again
//! without it, and the line says so. Once writing, the encoder is asked what
//! it holds for each setting, which is what it really accepted.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate, CODECAPI_AVEncCommonQuality,
    CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize, ICodecAPI,
    IMFAttributes, IMFDXGIDeviceManager, IMFSinkWriter, IMFTransform, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE,
    MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_VIDEO_PRIMARIES, MF_MT_YUV_MATRIX,
    MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_D3D_MANAGER, MFCreateAttributes, MFCreateMediaType,
    MFCreateSinkWriterFromURL, MFMediaType_Video, MFNominalRange_0_255, MFNominalRange_16_235, MFT_FRIENDLY_NAME_Attribute,
    MFVideoFormat_H264, MFVideoInterlace_Progressive, MFVideoPrimaries_BT709, MFVideoTransferMatrix_BT709,
    eAVEncCommonRateControlMode_PeakConstrainedVBR, eAVEncCommonRateControlMode_Quality, eAVEncH264VProfile_High,
    eAVEncH264VProfile_Main,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::{VT_BOOL, VT_UI4, VT_UI8, VariantClear};
use windows::core::{GUID, Interface, PCWSTR, PWSTR};

// -- Crate Imports --
use crate::platform::file_move::wide;

/// How a variant's target bit rate is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bits {
    /// The source's own bits per pixel per frame over the output's pixels,
    /// never above the source's rate.
    Source,
    /// The recorder's formula: a tenth of a bit per pixel per frame.
    Recorder,
}

/// One set of encoder settings a trial compares.
#[derive(Clone, Copy, Debug)]
pub(super) struct Variant {
    pub(super) name: &'static str,
    pub(super) bits: Bits,
    /// The rate control mode, as `eAVEncCommonRateControlMode`.
    mode: i32,
    /// The quality level, 0 to 100.
    quality: Option<u32>,
    /// The target as the encoder's ceiling.
    ceiling: bool,
    /// The target as the encoder's mean.
    mean: bool,
    /// The H.264 profile, as `eAVEncH264VProfile`.
    profile: Option<i32>,
    b_frames: Option<u32>,
    /// A keyframe every this many seconds.
    keyframe_seconds: Option<u32>,
}

const QUALITY: i32 = eAVEncCommonRateControlMode_Quality.0;
const HIGH: Option<i32> = Some(eAVEncH264VProfile_High.0);
/// The settings an export starts from: quality control under the target as
/// a ceiling, High profile, no B-frames, a keyframe every 2 s.
pub(super) const EXPORT: Variant = Variant {
    name: "export",
    bits: Bits::Source,
    mode: QUALITY,
    quality: None,
    ceiling: true,
    mean: false,
    profile: HIGH,
    b_frames: Some(0),
    keyframe_seconds: Some(2),
};

impl Variant {
    /// This variant at quality `level`.
    pub(super) const fn at_quality(self, level: u32) -> Variant {
        Variant { quality: Some(level), ..self }
    }
}

/// Every variant a quality run compares: the recorder's own settings, the
/// export's, and the export's with one setting changed.
pub(super) const VARIANTS: [Variant; 8] = [
    Variant { name: "recorder", bits: Bits::Recorder, ceiling: false, profile: None, b_frames: None, keyframe_seconds: None, ..EXPORT },
    EXPORT,
    Variant { name: "export-q50", quality: Some(50), ..EXPORT },
    Variant { name: "export-q70", quality: Some(70), ..EXPORT },
    Variant { name: "export-q90", quality: Some(90), ..EXPORT },
    Variant { name: "export-pcvbr", mode: eAVEncCommonRateControlMode_PeakConstrainedVBR.0, mean: true, ..EXPORT },
    Variant { name: "export-main", profile: Some(eAVEncH264VProfile_Main.0), ..EXPORT },
    Variant { name: "export-b2", b_frames: Some(2), ..EXPORT },
];

/// What a writer is made for.
#[derive(Clone, Copy, Debug)]
pub(super) struct WriterSetup {
    pub(super) size: (u32, u32),
    pub(super) rate: (u32, u32),
    /// The BGRA subtype the frames come in.
    pub(super) subtype: GUID,
    pub(super) hardware: bool,
    pub(super) target_bits: u32,
}

/// A writer, ready for frames, and what its encoder said.
pub(super) struct TrialWriter {
    pub(super) writer: IMFSinkWriter,
    pub(super) stream: u32,
    /// `name=value` fields: the encoder, what was refused, what it holds.
    pub(super) said: String,
}

/// A writer on a new file at `path` for `setup`, set by `variant`.
pub(super) fn create(
    path: &Path,
    manager: &IMFDXGIDeviceManager,
    setup: WriterSetup,
    variant: &Variant,
) -> windows::core::Result<TrialWriter> {
    let mut last = None;
    for (parameters, profile) in [(true, true), (false, true), (true, false), (false, false)] {
        let _ = std::fs::remove_file(path);
        match attempt(path, manager, setup, variant, (parameters, profile)) {
            Ok((writer, stream)) => {
                let refused = format!("parameters={} profile={}", taken(parameters), taken(profile || variant.profile.is_none()));
                let said = format!("{refused} {}", held(&writer, stream));
                return Ok(TrialWriter { writer, stream, said });
            }
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(windows::core::Error::empty))
}

fn taken(kept: bool) -> &'static str {
    if kept { "taken" } else { "refused" }
}

fn packed(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// One try at the writer, with the encoding parameters and the profile or
/// without each.
fn attempt(
    path: &Path,
    manager: &IMFDXGIDeviceManager,
    setup: WriterSetup,
    variant: &Variant,
    (with_parameters, with_profile): (bool, bool),
) -> windows::core::Result<(IMFSinkWriter, u32)> {
    let name = wide(path);
    let ((width, height), (numerator, denominator)) = (setup.size, setup.rate);
    // SAFETY: Media Foundation runs on this thread; every object is made
    // and used here, and the path outlives the call that reads it.
    unsafe {
        let attributes = store(2)?;
        attributes.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, manager)?;
        if setup.hardware {
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        }
        let writer = MFCreateSinkWriterFromURL(PCWSTR(name.as_ptr()), None, &attributes)?;
        let output = MFCreateMediaType()?;
        let input = MFCreateMediaType()?;
        for (media_type, subtype) in [(&output, &MFVideoFormat_H264), (&input, &setup.subtype)] {
            media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            media_type.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            media_type.SetUINT64(&MF_MT_FRAME_SIZE, packed(width, height))?;
            media_type.SetUINT64(&MF_MT_FRAME_RATE, packed(numerator, denominator))?;
            media_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, packed(1, 1))?;
            media_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            media_type.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        }
        output.SetUINT32(&MF_MT_AVG_BITRATE, setup.target_bits)?;
        output.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        output.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        if let Some(profile) = variant.profile.filter(|_| with_profile) {
            output.SetUINT32(&MF_MT_MPEG2_PROFILE, profile as u32)?;
        }
        input.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4)?;
        input.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as u32)?;
        let stream = writer.AddStream(&output)?;
        let parameters = if with_parameters { Some(parameters(setup, variant)?) } else { None };
        writer.SetInputMediaType(stream, &input, parameters.as_ref())?;
        writer.BeginWriting()?;
        Ok((writer, stream))
    }
}

/// An empty attribute store sized for `count` values.
fn store(count: u32) -> windows::core::Result<IMFAttributes> {
    let mut attributes = None;
    // SAFETY: a valid out-param.
    unsafe { MFCreateAttributes(&mut attributes, count) }?;
    attributes.ok_or_else(windows::core::Error::empty)
}

/// The encoding parameters `variant` names, for `setup`.
fn parameters(setup: WriterSetup, variant: &Variant) -> windows::core::Result<IMFAttributes> {
    let attributes = store(6)?;
    let gop = variant.keyframe_seconds.map(|seconds| seconds * setup.rate.0 / setup.rate.1.max(1));
    let values = [
        (CODECAPI_AVEncCommonRateControlMode, Some(variant.mode as u32)),
        (CODECAPI_AVEncCommonQuality, variant.quality),
        (CODECAPI_AVEncCommonMaxBitRate, variant.ceiling.then_some(setup.target_bits)),
        (CODECAPI_AVEncCommonMeanBitRate, variant.mean.then_some(setup.target_bits)),
        (CODECAPI_AVEncMPVDefaultBPictureCount, variant.b_frames),
        (CODECAPI_AVEncMPVGOPSize, gop),
    ];
    for (key, value) in values {
        if let Some(value) = value {
            // SAFETY: a value on a store made here.
            unsafe { attributes.SetUINT32(&key, value) }?;
        }
    }
    Ok(attributes)
}

/// The encoder's name and what it holds for each setting.
pub(super) fn held(writer: &IMFSinkWriter, stream: u32) -> String {
    let named = [
        ("rate_mode", CODECAPI_AVEncCommonRateControlMode),
        ("quality", CODECAPI_AVEncCommonQuality),
        ("max_bits", CODECAPI_AVEncCommonMaxBitRate),
        ("mean_bits", CODECAPI_AVEncCommonMeanBitRate),
        ("b_frames", CODECAPI_AVEncMPVDefaultBPictureCount),
        ("gop", CODECAPI_AVEncMPVGOPSize),
    ];
    let encoder = encoder_name(writer, stream).unwrap_or_else(|| "unnamed".to_owned());
    let Some(codec) = service::<ICodecAPI>(writer, stream) else {
        return format!("encoder={encoder} held=unreadable");
    };
    let mut fields = format!("encoder={encoder}");
    for (name, key) in named {
        // SAFETY: a value read from the live encoder; the variant is read
        // by its type and cleared after.
        let value = unsafe {
            match codec.GetValue(&key) {
                Ok(mut value) => {
                    let fields = &value.Anonymous.Anonymous;
                    let text = match fields.vt {
                        VT_UI4 => fields.Anonymous.ulVal.to_string(),
                        VT_UI8 => fields.Anonymous.ullVal.to_string(),
                        VT_BOOL => (fields.Anonymous.boolVal.0 != 0).to_string(),
                        other => format!("vt{}", other.0),
                    };
                    let _ = VariantClear(&mut value);
                    text
                }
                Err(_) => "none".to_owned(),
            }
        };
        fields.push_str(&format!(" held_{name}={value}"));
    }
    fields
}

/// The writer's object of type `T` for `stream`: its encoder.
fn service<T: Interface>(writer: &IMFSinkWriter, stream: u32) -> Option<T> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: valid pointers; a filled pointer is an owned reference of `T`.
    unsafe {
        writer.GetServiceForStream(stream, &GUID::zeroed(), &T::IID, &mut raw).ok()?;
        (!raw.is_null()).then(|| T::from_raw(raw))
    }
}

/// The encoder's friendly name, spaces as dashes, so the line stays one
/// field per word.
fn encoder_name(writer: &IMFSinkWriter, stream: u32) -> Option<String> {
    let transform = service::<IMFTransform>(writer, stream)?;
    // SAFETY: a string the attributes allocate, read and freed once.
    unsafe {
        let attributes = transform.GetAttributes().ok()?;
        let (mut text, mut length) = (PWSTR::null(), 0u32);
        attributes.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut text, &mut length).ok()?;
        let name = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
        name.map(|name| name.replace(' ', "-"))
    }
}
