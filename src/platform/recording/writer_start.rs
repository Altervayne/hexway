//! Starting a sink writer on a media sink: the writer reaches the encoder
//! through the device manager, asks for a hardware encoder when the format
//! says so, and hands the encoder its settings as encoding parameters. An
//! encoder that refuses those settings keeps its own and the writer goes on;
//! one that refuses the frames themselves is a failure. With sound, the
//! writer's second stream takes 16-bit PCM.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonQuality, CODECAPI_AVEncCommonRateControlMode,
    CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize, IMFAttributes, IMFDXGIDeviceManager, IMFMediaSink,
    IMFSinkWriter, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_D3D_MANAGER, MFCreateAttributes,
    MFCreateSinkWriterFromMediaSink,
};

// -- Crate Imports --
use super::sound_stream::{SOUND_STREAM, pcm_input_type};
use super::video_format::{EncoderSettings, WriterFormat, input_type};
use super::{RecordingFailure, RecordingStep, failed_at};

/// A sink writer on `sink`, its inputs set and writing begun.
pub(super) fn start_writer(sink: &IMFMediaSink, manager: &IMFDXGIDeviceManager, format: WriterFormat) -> Result<IMFSinkWriter, RecordingFailure> {
    let attributes = attribute_store(2).map_err(failed_at(RecordingStep::Writer))?;
    // SAFETY: setting values on a store made here.
    unsafe {
        attributes.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, manager).map_err(failed_at(RecordingStep::Writer))?;
        if format.hardware {
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(failed_at(RecordingStep::Writer))?;
        }
    }
    // SAFETY: a live sink and attributes; the writer's streams are the
    // sink's: the video at index 0, the sound after it.
    let writer = unsafe { MFCreateSinkWriterFromMediaSink(sink, &attributes) }.map_err(failed_at(RecordingStep::Writer))?;
    let input = input_type(format).map_err(failed_at(RecordingStep::Format))?;
    let parameters = encoding_parameters(format.encoder);
    // SAFETY: the live writer, its stream 0 and a complete input type.
    let typed = unsafe { writer.SetInputMediaType(0, &input, parameters.as_ref().ok()) };
    if let Err(first) = typed {
        // Without the settings: which of the two the encoder refused.
        // SAFETY: as above, with no encoding parameters.
        match unsafe { writer.SetInputMediaType(0, &input, None) } {
            Ok(()) => eprintln!(
                "hexway: the encoder refused its rate control settings (hresult 0x{:08X}); it keeps its own",
                first.code().0 as u32
            ),
            Err(error) => {
                let ((in_width, in_height), (out_width, out_height)) = (format.input, format.output);
                eprintln!(
                    "hexway: the encoder refused {in_width} x {in_height} frames encoded at {out_width} x {out_height} \
                     (hresult 0x{:08X})",
                    error.code().0 as u32
                );
                return Err(failed_at(RecordingStep::Format)(error));
            }
        }
    }
    if format.sound {
        let pcm = pcm_input_type().map_err(failed_at(RecordingStep::Format))?;
        // SAFETY: the live writer, its sound stream and a complete PCM type.
        unsafe { writer.SetInputMediaType(SOUND_STREAM, &pcm, None) }.map_err(failed_at(RecordingStep::Format))?;
    }
    // SAFETY: the live writer, once its inputs are set.
    unsafe { writer.BeginWriting() }.map_err(failed_at(RecordingStep::Begin))?;
    Ok(writer)
}

/// The encoding parameters `settings` names; a setting left out stays the
/// encoder's own.
fn encoding_parameters(settings: EncoderSettings) -> windows::core::Result<IMFAttributes> {
    let values = [
        (CODECAPI_AVEncCommonRateControlMode, settings.rate_mode),
        (CODECAPI_AVEncCommonQuality, settings.quality),
        (CODECAPI_AVEncCommonMaxBitRate, settings.ceiling.then_some(settings.target_bits)),
        (CODECAPI_AVEncMPVDefaultBPictureCount, settings.b_frames),
        (CODECAPI_AVEncMPVGOPSize, settings.gop),
    ];
    let parameters = attribute_store(values.len() as u32)?;
    for (key, value) in values {
        if let Some(value) = value {
            // SAFETY: a value on a store made here.
            unsafe { parameters.SetUINT32(&key, value) }?;
        }
    }
    Ok(parameters)
}

/// An empty attribute store sized for `count` values.
fn attribute_store(count: u32) -> windows::core::Result<IMFAttributes> {
    let mut attributes: Option<IMFAttributes> = None;
    // SAFETY: a valid out-param.
    unsafe { MFCreateAttributes(&mut attributes, count) }?;
    attributes.ok_or_else(windows::core::Error::empty)
}
