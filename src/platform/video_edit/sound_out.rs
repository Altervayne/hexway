//! Sound played out loud: a shared-mode render stream on the default output
//! in the format the sound is decoded to, 48 kHz 16-bit stereo, the shared
//! engine converting it to the device's own. The caller tops its buffer up
//! and reads its clock: how far the device has played, as the audio clock
//! counts it, which is what the video is paced by. Stopping holds the clock
//! and a flush empties the buffer and sets the clock back to zero. A stream
//! stays on the device it opened, so it says when the default output has
//! become another one; a device that is gone fails the next call. Not
//! `Send`: every object lives and drops on the thread that opened it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
    IAudioClock, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX,
    eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

// -- Crate Imports --
use super::sound_source::{BLOCK, CHANNELS, RATE};
use super::{VideoEditFailure, VideoEditStep, failed_at};
use crate::platform::recording::endpoint_id;

/// The engine's buffer, in 100-nanosecond units: room for a busy thread's
/// late top-up.
const BUFFER_LENGTH: i64 = 1_000_000;

/// The audio clock read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundReading {
    /// How far the device has played since the last flush, in seconds.
    pub played: f64,
}

/// A shared-mode render stream on the default output.
pub struct SoundOut {
    client: IAudioClient,
    render: IAudioRenderClient,
    clock: IAudioClock,
    enumerator: IMMDeviceEnumerator,
    /// The endpoint's id, to tell it from a new default.
    endpoint: Option<String>,
    /// The clock's units a second.
    frequency: u64,
    buffer_frames: u32,
    _not_send: PhantomData<*const ()>,
}

impl SoundOut {
    /// A stopped stream on the default output. The current thread is in a
    /// COM apartment.
    pub fn open() -> Result<SoundOut, VideoEditFailure> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(BLOCK),
            nBlockAlign: BLOCK,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let failed = |error| failed_at(VideoEditStep::SoundOut)(error);
        // SAFETY: objects made in this thread's apartment and kept by the
        // value; the format outlives the call that reads it; the client is
        // stopped by `drop` on this thread.
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(failed)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).map_err(failed)?;
            let endpoint = endpoint_id(&device);
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(failed)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_LENGTH, 0, &format, None).map_err(failed)?;
            let render: IAudioRenderClient = client.GetService().map_err(failed)?;
            let clock: IAudioClock = client.GetService().map_err(failed)?;
            let frequency = clock.GetFrequency().map_err(failed)?;
            let buffer_frames = client.GetBufferSize().map_err(failed)?;
            Ok(SoundOut { client, render, clock, enumerator, endpoint, frequency, buffer_frames, _not_send: PhantomData })
        }
    }

    /// Write as many frames of `samples` (left then right) as the buffer
    /// has room for; the samples written come back.
    pub fn write(&self, samples: &[i16]) -> Result<usize, VideoEditFailure> {
        let failed = |error| failed_at(VideoEditStep::SoundOut)(error);
        // SAFETY: the engine's buffer holds `frames` frames of the format
        // asked for until it is released, written here as bytes, so its
        // alignment does not matter, and released whole.
        unsafe {
            let free = self.buffer_frames.saturating_sub(self.client.GetCurrentPadding().map_err(failed)?);
            let frames = free.min((samples.len() / usize::from(CHANNELS)) as u32);
            if frames == 0 {
                return Ok(0);
            }
            let data = self.render.GetBuffer(frames).map_err(failed)?;
            let count = frames as usize * usize::from(CHANNELS);
            let target = std::slice::from_raw_parts_mut(data, count * 2);
            for (pair, sample) in target.chunks_exact_mut(2).zip(&samples[..count]) {
                pair.copy_from_slice(&sample.to_le_bytes());
            }
            self.render.ReleaseBuffer(frames, 0).map_err(failed)?;
            Ok(count)
        }
    }

    /// Start playing, or go on after a stop.
    pub fn start(&self) -> Result<(), VideoEditFailure> {
        // SAFETY: the stream this value owns.
        unsafe { self.client.Start() }.map_err(failed_at(VideoEditStep::SoundOut))
    }

    /// Stop playing; the clock holds where it is.
    pub fn stop(&self) -> Result<(), VideoEditFailure> {
        // SAFETY: the stream this value owns.
        unsafe { self.client.Stop() }.map_err(failed_at(VideoEditStep::SoundOut))
    }

    /// Stop, empty the buffer, and set the clock back to zero.
    pub fn flush(&self) -> Result<(), VideoEditFailure> {
        self.stop()?;
        // SAFETY: the stopped stream this value owns.
        unsafe { self.client.Reset() }.map_err(failed_at(VideoEditStep::SoundOut))
    }

    /// The audio clock now.
    pub fn reading(&self) -> Result<SoundReading, VideoEditFailure> {
        let mut position = 0u64;
        // SAFETY: a valid out-param on the live clock.
        unsafe { self.clock.GetPosition(&mut position, None) }.map_err(failed_at(VideoEditStep::SoundOut))?;
        Ok(SoundReading { played: position as f64 / self.frequency.max(1) as f64 })
    }

    /// Whether the endpoint it plays on is still the default output. A look
    /// that fails, or an endpoint without an id, counts as yes: a stream on
    /// a device that is gone fails its next call instead.
    pub fn still_default(&self) -> bool {
        // SAFETY: asks this thread's enumerator for the default output.
        let current = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) };
        match (current, &self.endpoint) {
            (Ok(found), Some(endpoint)) => endpoint_id(&found).is_none_or(|id| id == *endpoint),
            _ => true,
        }
    }
}

impl Drop for SoundOut {
    fn drop(&mut self) {
        // SAFETY: stops the stream this value owns, on its thread.
        let _ = unsafe { self.client.Stop() };
    }
}
