//! The sound for a recording, from one of two devices: a loopback of the
//! default output, the mix every app plays there, or the default
//! microphone. Either is read as 48 kHz 16-bit stereo whatever the device's
//! own format, the shared engine converting it. Each packet carries the
//! performance counter's time its first frame was heard, so the recording
//! lays it on the video's clock, and sound lost in a glitch (a packet marked
//! discontinuous) leaves a gap the stamps show. The loopback is of the
//! endpoint, not of processes: excluding Hexway's own process tree would
//! also silence every app Hexway started, and Hexway plays no sound of its
//! own. A capture stays on the device it opened, so it says when the
//! default has become another one, and is opened again there. Whether a
//! microphone is there is asked of the enumerator alone: opening a stream
//! to find out would show the microphone in use. Every object lives and is
//! released on the thread that opened it.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::marker::PhantomData;
use std::ptr::null_mut;

// -- Windows Imports --
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, EDataFlow,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM,
    WAVEFORMATEX, eCapture, eConsole, eRender,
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

/// The device a capture reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundDevice {
    /// A loopback of the default output: the system's sound.
    SystemSound,
    /// The default microphone.
    Microphone,
}

impl SoundDevice {
    /// The endpoints its default is one of.
    fn flow(self) -> EDataFlow {
        match self {
            SoundDevice::SystemSound => eRender,
            SoundDevice::Microphone => eCapture,
        }
    }
}

/// Whether a microphone is the default capture device now. The current
/// thread is in a COM apartment.
pub fn microphone_present() -> bool {
    // SAFETY: an enumerator made in this thread's apartment and released
    // before the call returns; the device it finds is only dropped.
    unsafe {
        let made: windows::core::Result<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
        made.is_ok_and(|enumerator| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).is_ok())
    }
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

impl SoundFailure {
    /// Windows refused the device to this program: its privacy settings
    /// keep apps from the microphone.
    pub fn denied(self) -> bool {
        self.code == E_ACCESSDENIED.0 as u32
    }
}

impl Display for SoundFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "hresult 0x{:08X}", self.code)
    }
}

fn failed(error: windows::core::Error) -> SoundFailure {
    SoundFailure { code: error.code().0 as u32 }
}

/// A started capture of the default output or microphone. Not `Send`.
pub struct SoundCapture {
    capture: IAudioCaptureClient,
    client: IAudioClient,
    enumerator: IMMDeviceEnumerator,
    device: SoundDevice,
    /// The endpoint's id, to tell it from a new default.
    endpoint: Option<String>,
    _not_send: PhantomData<*const ()>,
}

impl SoundCapture {
    /// Start a capture of `device` on the endpoint that is its default now.
    pub fn open(device: SoundDevice) -> Result<SoundCapture, SoundFailure> {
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
        let converted = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let flags = match device {
            SoundDevice::SystemSound => converted | AUDCLNT_STREAMFLAGS_LOOPBACK,
            SoundDevice::Microphone => converted,
        };
        // SAFETY: objects made in this thread's apartment and kept by the
        // value; the format outlives the call that reads it; the client is
        // stopped by `drop` on this thread.
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(failed)?;
            let found = enumerator.GetDefaultAudioEndpoint(device.flow(), eConsole).map_err(failed)?;
            let endpoint = endpoint_id(&found);
            let client: IAudioClient = found.Activate(CLSCTX_ALL, None).map_err(failed)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_LENGTH, 0, &format, None).map_err(failed)?;
            let capture: IAudioCaptureClient = client.GetService().map_err(failed)?;
            client.Start().map_err(failed)?;
            Ok(SoundCapture { capture, client, enumerator, device, endpoint, _not_send: PhantomData })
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

    /// Whether the endpoint it reads is still its device's default. A look
    /// that fails, or an endpoint without an id, counts as yes: a capture
    /// on a device that is gone fails its next read instead.
    pub fn still_default(&self) -> bool {
        // SAFETY: asks this thread's enumerator for the default endpoint of
        // its device.
        let current = unsafe { self.enumerator.GetDefaultAudioEndpoint(self.device.flow(), eConsole) };
        match (current, &self.endpoint) {
            (Ok(found), Some(endpoint)) => endpoint_id(&found).is_none_or(|id| id == *endpoint),
            _ => true,
        }
    }
}

impl Drop for SoundCapture {
    fn drop(&mut self) {
        // SAFETY: stops the client this value started, on its thread.
        let _ = unsafe { self.client.Stop() };
    }
}

/// The endpoint id of `device`, when it gives one.
pub(in crate::platform) fn endpoint_id(device: &IMMDevice) -> Option<String> {
    // SAFETY: a live device; the id it allocates is taken and freed once.
    unsafe { device.GetId().ok().and_then(|id| take_text(id)) }
}
