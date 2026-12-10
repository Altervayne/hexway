//! Editing finished recordings: reading them back for the editor's player.
//! `source` decodes a recording's video, on the GPU when a device is there,
//! else on the CPU, scaled to the view's size, and seeks it to the stored
//! keyframe at or before a point (`keyframes` reads them from the file's
//! index), then decodes forward to the exact frame; `frame_layout` says
//! where a decoded frame's picture lies in its buffer. `sound_source`
//! decodes the sound to 48 kHz 16-bit stereo and `sound_out` plays it in
//! shared mode on the default output, with the clock the player paces its
//! frames by. An export (`transcode`) decodes on the GPU at the clip's own
//! size, crops each kept frame into a texture of its own, pixelates its
//! hidden regions from its own pixels (`frame_mosaic`), draws the marks
//! over it (`plate_compositor`) and writes it through the recorder's writer;
//! `stored` reads what a video stream really spends. Every COM object here
//! is made, used and released on the thread that made it; only safe values
//! leave the module. The by-hand trials (`trial`) measured how Media
//! Foundation seeks, scales, decodes and encodes real recordings and how
//! WASAPI plays their sound.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};

// -- Crate Imports --
use super::recording::MediaFoundation;

// Submodules.
mod frame_layout;
mod frame_mosaic;
mod keyframes;
mod plate_compositor;
mod reader;
mod sound_out;
mod sound_source;
mod source;
#[cfg(test)]
mod source_tests;
mod stored;
mod transcode;
#[cfg(test)]
mod trial;

pub(in crate::platform) use frame_layout::{frame_layout, frame_rows};
pub(in crate::platform) use reader::duration_ms;
pub use sound_out::SoundOut;
pub use sound_source::SoundSource;
pub use source::{DecodedFrame, VideoFacts, VideoSource};
pub use stored::stored_video;
pub use transcode::{ExportFormat, ExportPlate, ExportRun, ExportSource, Transcode};
pub use frame_mosaic::ExportMosaic;

/// The step of reading or playing a recording that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoEditStep {
    /// Starting Media Foundation.
    MediaStart,
    /// Creating the decoding device or its manager.
    Device,
    /// Opening the file's video, or setting what it decodes to.
    Open,
    /// Finding the keyframes, in the file's index or its samples.
    Keyframes,
    /// Moving to a point.
    Seek,
    /// Reading a frame.
    Read,
    /// Copying a frame's pixels.
    Pixels,
    /// Opening or reading the file's sound.
    Sound,
    /// Opening or feeding the sound output.
    SoundOut,
    /// Playing the recording: the player broke off.
    Play,
    /// Drawing the marks over an export's frames.
    Plates,
    /// Creating an export's file or writing to it.
    Write,
    /// The hardware encoder would not write without B-frames, and the
    /// software encoder does not take the size.
    BFrames,
    /// Finishing an export's file.
    Finish,
}

impl VideoEditStep {
    fn describe(self) -> &'static str {
        match self {
            VideoEditStep::MediaStart => "starting Media Foundation",
            VideoEditStep::Device => "creating the decoding device",
            VideoEditStep::Open => "opening the recording's video",
            VideoEditStep::Keyframes => "finding the recording's keyframes",
            VideoEditStep::Seek => "seeking in the recording",
            VideoEditStep::Read => "reading a frame",
            VideoEditStep::Pixels => "copying a frame's pixels",
            VideoEditStep::Sound => "reading the recording's sound",
            VideoEditStep::SoundOut => "playing the sound",
            VideoEditStep::Play => "playing the recording",
            VideoEditStep::Plates => "drawing the marks over the export",
            VideoEditStep::Write => "writing the export",
            VideoEditStep::BFrames => "turning off the hardware encoder's B-frames",
            VideoEditStep::Finish => "finishing the export",
        }
    }
}

/// Why a step failed: the step and Windows' code for it, 0 when Windows
/// gave none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoEditFailure {
    pub step: VideoEditStep,
    pub code: u32,
}

impl VideoEditFailure {
    /// Whether the graphics device was lost: a driver reset, a removed
    /// adapter, or a hung GPU.
    pub fn is_device_lost(&self) -> bool {
        [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DEVICE_HUNG]
            .iter()
            .any(|lost| lost.0 as u32 == self.code)
    }
}

impl Display for VideoEditFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.code {
            0 => write!(formatter, "{} failed", self.step.describe()),
            code => write!(formatter, "{} failed (hresult 0x{code:08X})", self.step.describe()),
        }
    }
}

/// Media Foundation started on this thread, for the sources and the sound
/// opened on it; shut down when dropped, which comes after them. Not
/// `Send`.
pub struct MediaStarted {
    _media: MediaFoundation,
}

/// Start Media Foundation on this thread.
pub fn start_media() -> Result<MediaStarted, VideoEditFailure> {
    let media = MediaFoundation::start().map_err(|failure| VideoEditFailure { step: VideoEditStep::MediaStart, code: failure.code })?;
    Ok(MediaStarted { _media: media })
}

/// The failure of `step`, for mapping a windows-rs error.
fn failed_at(step: VideoEditStep) -> impl FnOnce(windows::core::Error) -> VideoEditFailure {
    move |error| VideoEditFailure { step, code: error.code().0 as u32 }
}

/// The failure of `step` when Windows gave no code.
fn refused_at(step: VideoEditStep) -> VideoEditFailure {
    VideoEditFailure { step, code: 0 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{VideoEditFailure, VideoEditStep};

    #[test]
    fn a_failure_names_its_step_and_code() {
        let lost = VideoEditFailure { step: VideoEditStep::Read, code: 0x887A_0005 };
        assert_eq!(lost.to_string(), "reading a frame failed (hresult 0x887A0005)");
        assert!(lost.is_device_lost());
        let plain = VideoEditFailure { step: VideoEditStep::Keyframes, code: 0 };
        assert_eq!(plain.to_string(), "finding the recording's keyframes failed");
        assert!(!plain.is_device_lost());
    }
}
