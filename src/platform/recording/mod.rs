//! Recording one screen into an MP4 file, entirely on the thread that
//! records. The recorder's own D3D11 device sits on the adapter showing the
//! screen (`recording_device`); Windows.Graphics.Capture hands it that
//! screen's composed frames, the cursor included when asked, and the newest
//! is cropped on the GPU (`capture_session`); a Media Foundation sink writer
//! encodes the crops as H.264 into fragmented MP4, so a file cut short still
//! plays to its last fragment (`video_writer`), with the sound as AAC beside
//! it when asked (`sound_stream`). `screen_recorder` puts the three
//! together, `encoder_probe` says which H.264 encoders exist, and
//! `frame_clock` paces the frames and carries the stop. The system's sound
//! and the microphone are each read on a thread of their own
//! (`audio_capture`). A finished file's first frame is read back for the
//! history's thumbnail (`first_frame`). The clicks a recording marks are
//! heard by a mouse hook (`click_hook`) and drawn as rings on a copy of the
//! frame (`ring_compositor`). Every COM object here is
//! made, used and released on the thread that made it; only safe values and
//! a stop that any thread can raise leave the module.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};
use windows::core::HRESULT;

// Submodules.
mod audio_capture;
mod capture_session;
mod click_hook;
mod encoder_probe;
mod first_frame;
mod frame_clock;
mod media_foundation;
mod recording_device;
mod ring_compositor;
mod screen_recorder;
mod sound_stream;
mod video_format;
mod video_writer;
mod writer_start;

pub use audio_capture::{CapturedSound, SoundCapture, SoundDevice, SoundFailure, microphone_present, performance_time};
pub use click_hook::{ClickSource, RawClick};
pub use encoder_probe::{EncoderProbe, probe_video_encoders};
pub use first_frame::{FirstFrame, first_frame};
pub use frame_clock::{ClockWake, FrameClock, RecordingStop, lower_thread_priority};
pub(in crate::platform) use audio_capture::endpoint_id;
pub(in crate::platform) use media_foundation::MediaFoundation;
pub(in crate::platform) use recording_device::RecordingDevice;
pub use recording_device::screen_present;
pub use ring_compositor::{RingInk, RingMark};
pub(in crate::platform) use ring_compositor::{DeviceLock, target_bitmap};
pub use screen_recorder::{FrameNews, RecordingSetup, ScreenRecorder};
pub use video_format::average_bitrate;
pub(in crate::platform) use video_format::{EncoderSettings, WriterFormat};
pub(in crate::platform) use video_writer::VideoWriter;

/// The step of a recording that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingStep {
    /// Starting Media Foundation.
    MediaStart,
    /// Listing the H.264 encoders.
    EncoderProbe,
    /// Finding the recorded screen: gone, or no longer where it was.
    Screen,
    /// Finding the graphics adapter that shows the screen.
    Adapter,
    /// Creating the recorder's D3D11 device.
    Device,
    /// Creating the capture item, its frame pool or its session.
    Capture,
    /// Taking a frame from the capture, or copying it.
    Frame,
    /// Creating the textures frames are copied into.
    Textures,
    /// Creating the partial file.
    File,
    /// Creating the media sink or the sink writer.
    Writer,
    /// Setting what the encoder takes and gives: the frame sizes and format.
    Format,
    /// Giving the encoder a setting the file cannot go without.
    Settings,
    /// Starting to write.
    Begin,
    /// Writing a frame.
    Write,
    /// Writing the sound.
    Sound,
    /// Finishing the file.
    Finalize,
    /// Closing the finished file.
    Close,
    /// The frame clock or the stop.
    Clock,
    /// Reading a finished recording's first frame back.
    FirstFrame,
    /// Starting the hook that hears the clicks a recording marks.
    Clicks,
    /// Making or drawing the rings that mark the clicks.
    Rings,
}

impl RecordingStep {
    fn describe(self) -> &'static str {
        match self {
            RecordingStep::MediaStart => "starting Media Foundation",
            RecordingStep::EncoderProbe => "listing the H.264 encoders",
            RecordingStep::Screen => "finding the recorded screen",
            RecordingStep::Adapter => "finding the screen's graphics adapter",
            RecordingStep::Device => "creating the recording device",
            RecordingStep::Capture => "starting the screen capture",
            RecordingStep::Frame => "taking a captured frame",
            RecordingStep::Textures => "creating the frame textures",
            RecordingStep::File => "creating the recording file",
            RecordingStep::Writer => "creating the sink writer",
            RecordingStep::Format => "setting the encoder's frame size and format",
            RecordingStep::Settings => "giving the encoder a setting it needs",
            RecordingStep::Begin => "starting to write",
            RecordingStep::Write => "writing a frame",
            RecordingStep::Sound => "writing the sound",
            RecordingStep::Finalize => "finishing the file",
            RecordingStep::Close => "closing the file",
            RecordingStep::Clock => "pacing the frames",
            RecordingStep::FirstFrame => "reading a recording's first frame",
            RecordingStep::Clicks => "starting the click hook",
            RecordingStep::Rings => "drawing the click rings",
        }
    }
}

/// Why a recording step failed: the step and Windows' code for it, 0 when
/// Windows gave none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingFailure {
    pub step: RecordingStep,
    pub code: u32,
}

impl RecordingFailure {
    /// Whether the partial file was not created because its name is taken.
    pub fn is_name_taken(&self) -> bool {
        let taken = [ERROR_FILE_EXISTS, ERROR_ALREADY_EXISTS].map(|error| HRESULT::from_win32(error.0).0 as u32);
        self.step == RecordingStep::File && taken.contains(&self.code)
    }

    /// Whether the graphics device was lost: a driver reset, a removed
    /// adapter, or a hung GPU.
    pub fn is_device_lost(&self) -> bool {
        [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DEVICE_HUNG]
            .iter()
            .any(|lost| lost.0 as u32 == self.code)
    }
}

impl Display for RecordingFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.code {
            0 => write!(formatter, "{} failed", self.step.describe()),
            code => write!(formatter, "{} failed (hresult 0x{code:08X})", self.step.describe()),
        }
    }
}

/// The failure of `step`, for mapping a windows-rs error.
fn failed_at(step: RecordingStep) -> impl FnOnce(windows::core::Error) -> RecordingFailure {
    move |error| RecordingFailure { step, code: error.code().0 as u32 }
}

/// The failure of `step` when Windows gave no code.
fn refused_at(step: RecordingStep) -> RecordingFailure {
    RecordingFailure { step, code: 0 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordingFailure, RecordingStep};

    #[test]
    fn a_failure_names_its_step_and_code() {
        let failure = RecordingFailure { step: RecordingStep::Write, code: 0x887A_0005 };
        assert_eq!(failure.to_string(), "writing a frame failed (hresult 0x887A0005)");
        assert!(failure.is_device_lost());
        let plain = RecordingFailure { step: RecordingStep::Screen, code: 0 };
        assert_eq!(plain.to_string(), "finding the recorded screen failed");
        assert!(!plain.is_device_lost());
    }

    #[test]
    fn only_a_file_step_that_found_its_name_taken_is_a_taken_name() {
        assert!(RecordingFailure { step: RecordingStep::File, code: 0x8007_0050 }.is_name_taken());
        assert!(RecordingFailure { step: RecordingStep::File, code: 0x8007_00B7 }.is_name_taken());
        assert!(!RecordingFailure { step: RecordingStep::File, code: 0x8007_0005 }.is_name_taken());
        assert!(!RecordingFailure { step: RecordingStep::Writer, code: 0x8007_0050 }.is_name_taken());
    }
}
