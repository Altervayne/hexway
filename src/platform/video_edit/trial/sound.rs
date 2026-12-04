//! Playing a clip's sound through WASAPI, as a preview would: the AAC
//! decoded once to 48 kHz 16-bit stereo, then played in shared mode on the
//! default output, looped, for five minutes, the buffer topped up every
//! 10 ms. The audio clock's position is read against the performance
//! counter's time it names, so its drift is measured from the clock alone;
//! then a pause (the clock must hold), a resume, and a seek's flush (a reset,
//! then a start from the middle) are timed. It plays out loud.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
    IAudioClock, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole,
    eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

// -- Crate Imports --
use super::{clips, measure, trial_thread};
use crate::platform::video_edit::sound_source::{BLOCK, CHANNELS, RATE, SoundSource};
/// The play's length.
const PLAY: Duration = Duration::from_secs(300);
/// The engine's buffer, in 100-nanosecond units.
const BUFFER_LENGTH: i64 = 1_000_000;
const TOP_UP: Duration = Duration::from_millis(10);
/// The longest a start may take to move the clock before it counts as none.
const MOST_START: Duration = Duration::from_secs(2);

/// Prints the sound decoded, the start's delay, the drift at each minute,
/// then the pause, resume and seek lines. A clip with no sound says so.
#[test]
#[ignore = "plays the sound of the clip named by HEXWAY_TRIAL_CLIP_1080 out loud for five minutes; run by hand"]
fn sound_plays_on_a_steady_clock() {
    const GATE: &str = "g6";
    let Some(clip) = clips(GATE, &["1080"]).into_iter().next() else {
        return;
    };
    let _thread = trial_thread();
    let Some(pcm) = decoded_sound(&clip.path) else {
        measure(GATE, clip.label, "sound=none");
        return;
    };
    let seconds = pcm.len() as f64 / f64::from(RATE * u32::from(CHANNELS));
    measure(GATE, clip.label, &format!("decoded_seconds={seconds:.2}"));
    let player = Player::open().expect("the default output opens");
    measure(GATE, clip.label, &format!("clock_frequency={} buffer_frames={}", player.frequency, player.buffer_frames));
    let mut cursor = 0;
    player.fill(&pcm, &mut cursor).expect("the buffer fills");
    let start_ms = player.start_until_moving(0).expect("the clock moves");
    measure(GATE, clip.label, &format!("start_ms={start_ms:.1}"));
    let anchor = player.position().expect("the clock reads");
    let begun = Instant::now();
    let mut minute = 1;
    while begun.elapsed() < PLAY {
        std::thread::sleep(TOP_UP);
        player.fill(&pcm, &mut cursor).expect("the buffer fills");
        if begun.elapsed() >= Duration::from_secs(60 * minute) {
            let now = player.position().expect("the clock reads");
            let clock = (now.0 - anchor.0) as f64 / player.frequency as f64;
            let counter = (now.1 - anchor.1) as f64 / 1e7;
            let drift_ms = (clock - counter) * 1000.0;
            measure(
                GATE,
                clip.label,
                &format!("minute={minute} drift_ms={drift_ms:.3} drift_per_minute_ms={:.3}", drift_ms / (counter / 60.0)),
            );
            minute += 1;
        }
    }
    // SAFETY: the started client this test owns.
    unsafe { player.client.Stop() }.expect("the play pauses");
    let held = player.position().expect("the clock reads").0;
    std::thread::sleep(Duration::from_millis(500));
    let after = player.position().expect("the clock reads").0;
    let moved_ms = after.saturating_sub(held) as f64 * 1000.0 / player.frequency as f64;
    measure(GATE, clip.label, &format!("pause moved_ms={moved_ms:.3}"));
    let resume_ms = player.start_until_moving(after).expect("the clock moves again");
    measure(GATE, clip.label, &format!("resume_ms={resume_ms:.1}"));
    // SAFETY: as above; a reset needs the client stopped.
    unsafe {
        player.client.Stop().expect("the play stops");
        player.client.Reset().expect("the buffer flushes");
    }
    let reset_at = player.position().expect("the clock reads").0;
    cursor = pcm.len() / 2 / usize::from(CHANNELS) * usize::from(CHANNELS);
    player.fill(&pcm, &mut cursor).expect("the buffer fills");
    let seek_ms = player.start_until_moving(reset_at).expect("the clock moves after the seek");
    measure(GATE, clip.label, &format!("seek reset_position={reset_at} seek_start_ms={seek_ms:.1}"));
}

/// The sound of the clip at `path` as 48 kHz 16-bit stereo, left then
/// right, decoded whole by the editor's own sound source; none when it has
/// no sound.
fn decoded_sound(path: &std::path::Path) -> Option<Vec<i16>> {
    let mut source = SoundSource::open(path).ok()?;
    let mut samples = Vec::new();
    while !source.ended() {
        source.read(&mut samples).ok()?;
    }
    (!samples.is_empty()).then_some(samples)
}

/// A shared-mode render stream on the default output.
struct Player {
    client: IAudioClient,
    render: IAudioRenderClient,
    clock: IAudioClock,
    /// The clock's units a second.
    frequency: u64,
    buffer_frames: u32,
}

impl Player {
    fn open() -> windows::core::Result<Player> {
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
        // SAFETY: objects made in this thread's apartment and kept by the
        // value; the format outlives the call that reads it.
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_LENGTH, 0, &format, None)?;
            let render: IAudioRenderClient = client.GetService()?;
            let clock: IAudioClock = client.GetService()?;
            Ok(Player { frequency: clock.GetFrequency()?, buffer_frames: client.GetBufferSize()?, client, render, clock })
        }
    }

    /// Top the buffer up from `pcm` at `cursor`, looping at its end.
    fn fill(&self, pcm: &[i16], cursor: &mut usize) -> windows::core::Result<()> {
        // SAFETY: the engine's buffer holds `free` frames of the format
        // asked for until it is released, written here as bytes, so its
        // alignment does not matter, and released whole.
        unsafe {
            let free = self.buffer_frames - self.client.GetCurrentPadding()?;
            if free == 0 {
                return Ok(());
            }
            let data = self.render.GetBuffer(free)?;
            let target = std::slice::from_raw_parts_mut(data, free as usize * usize::from(BLOCK));
            for pair in target.chunks_exact_mut(2) {
                pair.copy_from_slice(&pcm[*cursor].to_le_bytes());
                *cursor = (*cursor + 1) % pcm.len();
            }
            self.render.ReleaseBuffer(free, 0)
        }
    }

    /// The clock's position and the performance counter's time it was at,
    /// in 100-nanosecond units.
    fn position(&self) -> windows::core::Result<(u64, u64)> {
        let (mut position, mut counter) = (0u64, 0u64);
        // SAFETY: valid out-params on the live clock.
        unsafe { self.clock.GetPosition(&mut position, Some(&mut counter)) }?;
        Ok((position, counter))
    }

    /// Start the stream and wait for the clock to pass `from`: the time
    /// that took, in milliseconds.
    fn start_until_moving(&self, from: u64) -> windows::core::Result<f64> {
        let begun = Instant::now();
        // SAFETY: the stream this value owns, stopped or never started.
        unsafe { self.client.Start() }?;
        while self.position()?.0 <= from {
            if begun.elapsed() > MOST_START {
                return Err(windows::core::Error::empty());
            }
            // Yielded rather than slept: a sleep is as coarse as the system
            // timer, too coarse for the time being measured.
            std::thread::yield_now();
        }
        Ok(begun.elapsed().as_secs_f64() * 1000.0)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: stops the stream this value owns, on its thread.
        let _ = unsafe { self.client.Stop() };
    }
}
