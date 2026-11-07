//! The system's sound for a recording: a loopback of the default output,
//! the mix every app plays there, read as 48 kHz 16-bit stereo whatever the
//! device's own format, the shared engine converting it. Each packet carries
//! the performance counter's time its first frame was heard, so the
//! recording lays it on the video's clock, and sound lost in a glitch (a
//! packet marked discontinuous) leaves a gap the stamps show. The loopback
//! is of the endpoint, not of processes: excluding Hexway's own process tree
//! would also silence every app Hexway started, and Hexway plays no sound of
//! its own. A loopback stays on the device it opened, so the capture says
//! when the default output has become another one, and is opened again
//! there. Every object lives and is released on the thread that opened it.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::marker::PhantomData;
use std::ptr::null_mut;

// -- Windows Imports --
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM,
    WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::Media::MediaFoundation::MFGetSystemTime;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

// -- Crate Imports --
use super::super::sound::take_text;

/// The format asked of the engine.
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const BITS_PER_SAMPLE: u16 = 16;
/// The capture buffer's length, in 100-nanosecond units: room for the reads
/// a busy thread misses.
const BUFFER_LENGTH: i64 = 10_000_000;

/// The performance counter's time now, in 100-nanosecond units: the clock
/// each packet's time is read on.
pub fn performance_time() -> i64 {
    // SAFETY: reads the system's clock; no state is touched.
    unsafe { MFGetSystemTime() }
}

/// Sound read from the capture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedSound {
    /// The performance counter's time its first frame was heard, in
    /// 100-nanosecond units; none when Windows says its time is wrong.
    pub heard: Option<i64>,
    /// Its frames, each left then right.
    pub samples: Vec<i16>,
}

/// Why the capture could not be opened or read: Windows' code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundFailure {
    pub code: u32,
}

impl Display for SoundFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "hresult 0x{:08X}", self.code)
    }
}

fn failed(error: windows::core::Error) -> SoundFailure {
    SoundFailure { code: error.code().0 as u32 }
}

/// A started loopback of the default output. Not `Send`.
pub struct SystemSoundCapture {
    capture: IAudioCaptureClient,
    client: IAudioClient,
    enumerator: IMMDeviceEnumerator,
    /// The endpoint's id, to tell it from a new default.
    endpoint: Option<String>,
    _not_send: PhantomData<*const ()>,
}

impl SystemSoundCapture {
    /// Start a loopback of the output that is the default now.
    pub fn open() -> Result<SystemSoundCapture, SoundFailure> {
        let block = CHANNELS * BITS_PER_SAMPLE / 8;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: BITS_PER_SAMPLE,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: objects made in this thread's apartment and kept by the
        // value; the format outlives the call that reads it; the client is
        // stopped by `drop` on this thread.
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(failed)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).map_err(failed)?;
            let endpoint = endpoint_id(&device);
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(failed)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_LENGTH, 0, &format, None).map_err(failed)?;
            let capture: IAudioCaptureClient = client.GetService().map_err(failed)?;
            client.Start().map_err(failed)?;
            Ok(SystemSoundCapture { capture, client, enumerator, endpoint, _not_send: PhantomData })
        }
    }

    /// Every packet waiting, appended to `into`. A packet Windows marks
    /// silent comes as silence.
    pub fn read(&mut self, into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure> {
        loop {
            // SAFETY: the started capture this value owns.
            if unsafe { self.capture.GetNextPacketSize() }.map_err(failed)? == 0 {
                return Ok(());
            }
            let (mut data, mut frames, mut flags, mut heard) = (null_mut(), 0u32, 0u32, 0u64);
            // SAFETY: valid out-params; the packet is released below, once.
            unsafe { self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut heard)) }.map_err(failed)?;
            let count = frames as usize * usize::from(CHANNELS);
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            let samples = if silent || data.is_null() {
                vec![0; count]
            } else {
                // SAFETY: the engine's packet holds `frames` frames of the
                // format asked for, readable until it is released; read as
                // bytes, so its alignment does not matter.
                let bytes = unsafe { std::slice::from_raw_parts(data, count * 2) };
                bytes.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect()
            };
            // SAFETY: releases the packet taken above, whole.
            unsafe { self.capture.ReleaseBuffer(frames) }.map_err(failed)?;
            let stamped = flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0;
            into.push(CapturedSound { heard: stamped.then_some(heard as i64), samples });
        }
    }

    /// Whether the output it reads is still the default one. A look that
    /// fails, or an endpoint without an id, counts as yes: a capture on a
    /// device that is gone fails its next read instead.
    pub fn still_default(&self) -> bool {
        // SAFETY: asks this thread's enumerator for its default render
        // device.
        let current = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) };
        match (current, &self.endpoint) {
            (Ok(device), Some(endpoint)) => endpoint_id(&device).is_none_or(|id| id == *endpoint),
            _ => true,
        }
    }
}

impl Drop for SystemSoundCapture {
    fn drop(&mut self) {
        // SAFETY: stops the client this value started, on its thread.
        let _ = unsafe { self.client.Stop() };
    }
}

/// The endpoint id of `device`, when it gives one.
fn endpoint_id(device: &IMMDevice) -> Option<String> {
    // SAFETY: a live device; the id it allocates is taken and freed once.
    unsafe { device.GetId().ok().and_then(|id| take_text(id)) }
}
