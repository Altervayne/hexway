//! Starting a sink writer on a media sink: the writer reaches the encoder
//! through the device manager, asks for a hardware encoder when the format
//! says so, and hands the encoder its settings as encoding parameters. An
//! encoder that refuses the set is tried with each setting on its own, so one
//! refusal never drops the others: it keeps its own value for each setting it
//! refuses, and the writer goes on, unless the format cannot go without its
//! B-frame count. One that refuses the frames themselves is a failure. With
//! sound, the writer's second stream takes 16-bit PCM.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonQuality, CODECAPI_AVEncCommonRateControlMode,
    CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize, IMFAttributes, IMFDXGIDeviceManager, IMFMediaSink,
    IMFSinkWriter, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_D3D_MANAGER, MFCreateAttributes,
    MFCreateSinkWriterFromMediaSink,
};
use windows::core::GUID;

// -- Crate Imports --
use super::sound_stream::{SOUND_STREAM, pcm_input_type};
use super::video_format::{EncoderSettings, WriterFormat, input_type};
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};

/// A setting the encoder is asked for: its name in the error stream, its
/// key and its value.
type Setting = (&'static str, GUID, u32);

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
    let mut last = None;
    let settled = settle(&asked_settings(format.encoder), |chosen| {
        // SAFETY: the live writer, its stream 0 and a complete input type;
        // no settings at all is no parameter store.
        let typed = encoding_parameters(chosen).and_then(|parameters| unsafe { writer.SetInputMediaType(0, &input, parameters.as_ref()) });
        typed.inspect_err(|error| last = Some(error.clone())).is_ok()
    });
    let Some(refused) = settled else {
        let error = last.unwrap_or_else(windows::core::Error::empty);
        let ((in_width, in_height), (out_width, out_height)) = (format.input, format.output);
        eprintln!(
            "hexway: the encoder refused {in_width} x {in_height} frames encoded at {out_width} x {out_height} (hresult 0x{:08X})",
            error.code().0 as u32
        );
        return Err(failed_at(RecordingStep::Format)(error));
    };
    if !refused.is_empty() {
        let names: Vec<&str> = refused.iter().map(|(name, ..)| *name).collect();
        eprintln!("hexway: the encoder refused its {} setting; it keeps its own", names.join(", "));
    }
    if format.encoder.b_frames_required && refused.iter().any(|(_, key, _)| *key == CODECAPI_AVEncMPVDefaultBPictureCount) {
        return Err(refused_at(RecordingStep::Settings));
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

/// Which of `asked` the encoder refuses, `takes` setting the input with the
/// settings it is given and saying whether the encoder took them: the whole
/// set first, then each setting on its own, then those taken alone together
/// again, so the last call that succeeds is the set the writer keeps. Settings
/// taken alone but refused together are all dropped. None when the input is
/// refused even with no setting.
fn settle<Item: Copy>(asked: &[Item], mut takes: impl FnMut(&[Item]) -> bool) -> Option<Vec<Item>> {
    if takes(asked) {
        return Some(Vec::new());
    }
    let (mut taken, mut refused) = (Vec::new(), Vec::new());
    for &setting in asked {
        if takes(&[setting]) { taken.push(setting) } else { refused.push(setting) }
    }
    if !taken.is_empty() && takes(&taken) {
        return Some(refused);
    }
    refused.extend(taken);
    takes(&[]).then_some(refused)
}

/// The settings `settings` names; one left out stays the encoder's own.
fn asked_settings(settings: EncoderSettings) -> Vec<Setting> {
    let values = [
        ("rate control", CODECAPI_AVEncCommonRateControlMode, settings.rate_mode),
        ("quality", CODECAPI_AVEncCommonQuality, settings.quality),
        ("highest rate", CODECAPI_AVEncCommonMaxBitRate, settings.ceiling.then_some(settings.target_bits)),
        ("B-frame", CODECAPI_AVEncMPVDefaultBPictureCount, settings.b_frames),
        ("keyframe spacing", CODECAPI_AVEncMPVGOPSize, settings.gop),
    ];
    values.into_iter().filter_map(|(name, key, value)| Some((name, key, value?))).collect()
}

/// The encoding parameters holding `settings`; none for no setting.
fn encoding_parameters(settings: &[Setting]) -> windows::core::Result<Option<IMFAttributes>> {
    if settings.is_empty() {
        return Ok(None);
    }
    let parameters = attribute_store(settings.len() as u32)?;
    for (_, key, value) in settings {
        // SAFETY: a value on a store made here.
        unsafe { parameters.SetUINT32(key, *value) }?;
    }
    Ok(Some(parameters))
}

/// An empty attribute store sized for `count` values.
fn attribute_store(count: u32) -> windows::core::Result<IMFAttributes> {
    let mut attributes: Option<IMFAttributes> = None;
    // SAFETY: a valid out-param.
    unsafe { MFCreateAttributes(&mut attributes, count) }?;
    attributes.ok_or_else(windows::core::Error::empty)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EncoderSettings, asked_settings, settle};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// The sets of settings a fake encoder was given, in order.
    type Given = Rc<RefCell<Vec<Vec<u32>>>>;

    /// An encoder that refuses every set holding one of `refused`, and the
    /// input altogether when `frames` is false; the sets it was given.
    fn encoder(refused: &'static [u32], frames: bool) -> (impl FnMut(&[u32]) -> bool, Given) {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&calls);
        let takes = move |set: &[u32]| {
            seen.borrow_mut().push(set.to_vec());
            frames && !set.iter().any(|setting| refused.contains(setting))
        };
        (takes, calls)
    }

    #[test]
    fn a_set_the_encoder_takes_is_given_once_and_nothing_is_refused() {
        let (takes, calls) = encoder(&[], true);
        assert_eq!(settle(&[1, 2, 3], takes), Some(Vec::new()));
        assert_eq!(*calls.borrow(), [vec![1, 2, 3]]);
    }

    #[test]
    fn one_refused_setting_drops_only_itself_and_the_rest_are_given_together_last() {
        let (takes, calls) = encoder(&[2], true);
        assert_eq!(settle(&[1, 2, 3], takes), Some(vec![2]));
        assert_eq!(calls.borrow().last(), Some(&vec![1, 3]), "the set the writer keeps");
        let (takes, calls) = encoder(&[1, 2, 3], true);
        assert_eq!(settle(&[1, 2, 3], takes), Some(vec![1, 2, 3]), "every one refused");
        assert_eq!(calls.borrow().last(), Some(&Vec::new()), "the encoder's own settings");
    }

    #[test]
    fn settings_taken_alone_but_refused_together_all_go_and_refused_frames_are_a_failure() {
        let mut calls = Vec::new();
        let together_refused = |set: &[u32]| {
            calls.push(set.to_vec());
            set.len() < 2
        };
        assert_eq!(settle(&[1, 2], together_refused), Some(vec![1, 2]));
        assert_eq!(calls.last(), Some(&Vec::new()));
        let (takes, _) = encoder(&[], false);
        assert_eq!(settle(&[1, 2], takes), None, "the frames themselves are refused");
        let (takes, calls) = encoder(&[], true);
        assert_eq!(settle::<u32>(&[], takes), Some(Vec::new()));
        assert_eq!(*calls.borrow(), [Vec::<u32>::new()], "no setting: the input alone");
    }

    #[test]
    fn a_recording_asks_for_its_rate_control_quality_and_keyframe_spacing() {
        let names: Vec<&str> = asked_settings(EncoderSettings::recording((1920, 1080), 30)).iter().map(|(name, ..)| *name).collect();
        assert_eq!(names, ["rate control", "quality", "keyframe spacing"]);
    }
}
