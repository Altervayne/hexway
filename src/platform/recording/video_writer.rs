//! The file a recording, or an edited recording's export, is written to:
//! Media Foundation's sink writer over a fragmented MP4 sink, on a partial
//! file created only when its name is free, long paths included. The sink
//! writer reaches the encoder through a DXGI device manager on the device
//! the frames lie on, so they stay on the GPU, and asks for a hardware
//! encoder when told to (`video_format` says what it takes and gives and
//! how the encoder spends its bits; `writer_start` starts it). Each frame is
//! held as a sample until its length is known, then written. Asked for
//! sound, the file has an AAC stream beside the video (`sound_stream`).
//! The encoder may still read a frame's texture after its write returns,
//! so the caller never draws into one it handed over too soon. A
//! fragmented file plays to its last fragment even when it is never
//! finished. A file that fails before it is ready
//! holds nothing and is removed; one that stops later is always kept.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFByteStream, IMFDXGIDeviceManager, IMFMediaSink, IMFSample, IMFSinkWriter, MF_ACCESSMODE_WRITE,
    MF_E_SHUTDOWN, MF_FILEFLAGS_NONE, MF_OPENMODE_FAIL_IF_EXIST, MFCreateDXGISurfaceBuffer, MFCreateFMPEG4MediaSink,
    MFCreateFile, MFCreateSample,
};
use windows::core::{HRESULT, Interface, PCWSTR};

// -- Crate Imports --
use super::super::file_move::wide;
use super::recording_device::RecordingDevice;
use super::sound_stream::{SOUND_STREAM, aac_output_type, sound_sample};
use super::video_format::{WriterFormat, output_type};
use super::writer_start::start_writer;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};

/// A sink writer on its partial file.
pub(in crate::platform) struct VideoWriter {
    /// The frame waiting for its length.
    held: Option<IMFSample>,
    writer: IMFSinkWriter,
    sink: IMFMediaSink,
    stream: IMFByteStream,
    /// Held while the writer may hand frames to the encoder.
    _manager: IMFDXGIDeviceManager,
    /// The file has a sound stream.
    sound: bool,
    released: bool,
}

impl VideoWriter {
    /// A writer on a new file at `path`, refused when a file has that name.
    pub(in crate::platform) fn create(device: &RecordingDevice, path: &Path, format: WriterFormat) -> Result<VideoWriter, RecordingFailure> {
        let manager = device.manager().map_err(failed_at(RecordingStep::Writer))?;
        let name = wide(path);
        // SAFETY: a null-terminated path that outlives the call.
        let stream = unsafe {
            MFCreateFile(MF_ACCESSMODE_WRITE, MF_OPENMODE_FAIL_IF_EXIST, MF_FILEFLAGS_NONE, PCWSTR(name.as_ptr()))
        }
        .map_err(failed_at(RecordingStep::File))?;
        match writer_on(&stream, &manager, format) {
            Ok((writer, sink)) => {
                Ok(VideoWriter { held: None, writer, sink, stream, _manager: manager, sound: format.sound, released: false })
            }
            Err(failure) => {
                // SAFETY: closes the file this call created; it holds no frame.
                if let Err(error) = unsafe { stream.Close() } {
                    eprintln!("hexway: an unused recording file could not be closed (hresult 0x{:08X})", error.code().0 as u32);
                }
                if let Err(error) = std::fs::remove_file(path) {
                    eprintln!("hexway: an unused recording file could not be removed ({error})");
                }
                Err(failure)
            }
        }
    }

    /// Hold `texture` as the frame at `time`, in 100-nanosecond units, until
    /// its length is known. A frame already held is dropped unwritten.
    pub(in crate::platform) fn hold(&mut self, texture: &ID3D11Texture2D, time: i64) -> Result<(), RecordingFailure> {
        let hold_failed = || failed_at(RecordingStep::Write);
        // SAFETY: a texture on the device the writer's manager holds, kept
        // alive by the buffer while the encoder reads it.
        let buffer = unsafe { MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false) }.map_err(hold_failed())?;
        let planes: IMF2DBuffer = buffer.cast().map_err(hold_failed())?;
        // SAFETY: calls on the buffer and the sample made here.
        let sample = unsafe {
            let length = planes.GetContiguousLength().map_err(hold_failed())?;
            buffer.SetCurrentLength(length).map_err(hold_failed())?;
            let sample = MFCreateSample().map_err(hold_failed())?;
            sample.AddBuffer(&buffer).map_err(hold_failed())?;
            sample.SetSampleTime(time).map_err(hold_failed())?;
            sample
        };
        self.held = Some(sample);
        Ok(())
    }

    /// Write the held frame lasting `length`, in 100-nanosecond units.
    /// Blocks while the encoder catches up.
    pub(in crate::platform) fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure> {
        let sample = self.held.take().ok_or(refused_at(RecordingStep::Write))?;
        // SAFETY: the sample made by `hold`, handed once to the live
        // writer's only stream.
        unsafe {
            sample.SetSampleDuration(length).map_err(failed_at(RecordingStep::Write))?;
            self.writer.WriteSample(0, &sample).map_err(failed_at(RecordingStep::Write))
        }
    }

    /// The sink writer, for a trial that asks its encoder what it holds.
    #[cfg(test)]
    pub(in crate::platform) fn sink_writer(&self) -> &IMFSinkWriter {
        &self.writer
    }

    /// Whether the file has a sound stream.
    pub(super) fn has_sound(&self) -> bool {
        self.sound
    }

    /// Write `samples`, left then right, as the sound at `time` lasting
    /// `length`, in 100-nanosecond units.
    pub(in crate::platform) fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        if !self.sound {
            return Err(refused_at(RecordingStep::Sound));
        }
        let sample = sound_sample(time, length, samples).map_err(failed_at(RecordingStep::Sound))?;
        // SAFETY: a sample made here, handed once to the live writer's sound
        // stream.
        unsafe { self.writer.WriteSample(SOUND_STREAM, &sample) }.map_err(failed_at(RecordingStep::Sound))
    }

    /// Finish the file and close it, so it can be renamed. A file that will
    /// not close is a failure: its handle would hold the rename. The sink
    /// closes the stream when it shuts, so a stream that answers it is
    /// already closed (`close_outcome`) is not one.
    pub(in crate::platform) fn finish(mut self) -> Result<(), RecordingFailure> {
        self.held = None;
        // SAFETY: the live writer, finished once.
        unsafe { self.writer.Finalize() }.map_err(failed_at(RecordingStep::Finalize))?;
        self.released = true;
        self.shut_sink();
        // SAFETY: the stream this value owns, closed once.
        match unsafe { self.stream.Close() } {
            Err(error) if close_outcome(error.code()) == CloseOutcome::Failed => Err(failed_at(RecordingStep::Close)(error)),
            _ => Ok(()),
        }
    }

    fn shut_sink(&self) {
        // SAFETY: the sink this value owns; the writer does not shut a sink
        // it was given, so it is shut here, once.
        if let Err(error) = unsafe { self.sink.Shutdown() } {
            eprintln!("hexway: the recording's media sink did not shut down (hresult 0x{:08X})", error.code().0 as u32);
        }
    }

    /// Shut the sink and close the file of a recording that never finished,
    /// keeping what was written.
    fn release(&mut self) {
        if std::mem::replace(&mut self.released, true) {
            return;
        }
        self.shut_sink();
        // SAFETY: the stream this value owns, closed once.
        if let Err(error) = unsafe { self.stream.Close() }
            && close_outcome(error.code()) == CloseOutcome::Failed
        {
            eprintln!("hexway: the recording's partial file did not close (hresult 0x{:08X})", error.code().0 as u32);
        }
    }
}

/// What closing the stream answered, after the sink was shut.
#[derive(Debug, PartialEq, Eq)]
enum CloseOutcome {
    /// It closed.
    Closed,
    /// The sink's shutdown had closed it already: the stream answers that it
    /// is shut, or, from the file stream, an invalid argument.
    AlreadyClosed,
    /// It did not close, so its handle may still hold the file.
    Failed,
}

/// The meaning of the answer `code` to closing the stream.
fn close_outcome(code: HRESULT) -> CloseOutcome {
    if code.is_ok() {
        CloseOutcome::Closed
    } else if code == MF_E_SHUTDOWN || code == E_INVALIDARG {
        CloseOutcome::AlreadyClosed
    } else {
        CloseOutcome::Failed
    }
}

impl Drop for VideoWriter {
    fn drop(&mut self) {
        self.release();
    }
}

/// The fragmented MP4 sink on `stream` and a sink writer on it, ready to
/// write. A sink made before a later step fails is shut again.
fn writer_on(
    stream: &IMFByteStream,
    manager: &IMFDXGIDeviceManager,
    format: WriterFormat,
) -> Result<(IMFSinkWriter, IMFMediaSink), RecordingFailure> {
    let output = output_type(format).map_err(failed_at(RecordingStep::Format))?;
    let sound = format.sound.then(aac_output_type).transpose().map_err(failed_at(RecordingStep::Format))?;
    // SAFETY: an open stream, a complete video type and, with sound, a
    // complete AAC type.
    let sink = unsafe { MFCreateFMPEG4MediaSink(stream, &output, sound.as_ref()) }.map_err(failed_at(RecordingStep::Writer))?;
    match start_writer(&sink, manager, format) {
        Ok(writer) => Ok((writer, sink)),
        Err(failure) => {
            // SAFETY: shuts the sink made above, once.
            if let Err(error) = unsafe { sink.Shutdown() } {
                eprintln!("hexway: an unused media sink did not shut down (hresult 0x{:08X})", error.code().0 as u32);
            }
            Err(failure)
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CloseOutcome, close_outcome};
    use windows::Win32::Foundation::{E_INVALIDARG, S_OK};
    use windows::Win32::Media::MediaFoundation::MF_E_SHUTDOWN;
    use windows::core::HRESULT;

    #[test]
    fn a_stream_the_sink_already_closed_is_not_a_failure() {
        assert_eq!(close_outcome(S_OK), CloseOutcome::Closed);
        assert_eq!(close_outcome(MF_E_SHUTDOWN), CloseOutcome::AlreadyClosed);
        assert_eq!(close_outcome(E_INVALIDARG), CloseOutcome::AlreadyClosed);
        assert_eq!(close_outcome(HRESULT(0x8007_0057_u32 as i32)), CloseOutcome::AlreadyClosed);
    }

    #[test]
    fn any_other_answer_is_a_failed_close() {
        assert_eq!(close_outcome(HRESULT(0x8007_0020_u32 as i32)), CloseOutcome::Failed);
    }
}
