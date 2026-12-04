//! A recording's sound, decoded as it plays: the AAC stream read through
//! Media Foundation's source reader as 48 kHz 16-bit stereo, a packet at a
//! time, so a long recording is never held whole. A seek opens a fresh
//! reader and moves it once, then drops what the first packet holds before
//! the point, so the sound starts on the sample the point names. Not
//! `Send`: it lives and drops on the thread that opened it.

// -- Std Imports --
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFSourceReader, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MFAudioFormat_PCM,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::reader::seek;
use super::{VideoEditFailure, VideoEditStep, failed_at};
use crate::platform::file_move::wide;

/// The sound stream, as the reader names it.
const SOUND: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
/// Frames a second, and samples in a frame: left, then right.
pub(in crate::platform) const RATE: u32 = 48_000;
pub(in crate::platform) const CHANNELS: u16 = 2;
/// Bytes in one frame: two 16-bit samples.
pub(in crate::platform) const BLOCK: u16 = 4;

/// A recording's sound, open for decoding.
pub struct SoundSource {
    reader: IMFSourceReader,
    path: PathBuf,
    /// Frames still to drop from the start of the next packet.
    drop_frames: u64,
    /// The point sought, in 100-nanosecond units, until its packet comes.
    sought: Option<i64>,
    ended: bool,
    _not_send: PhantomData<*const ()>,
}

impl SoundSource {
    /// Open the sound of the recording at `path`, from its start.
    pub fn open(path: &Path) -> Result<SoundSource, VideoEditFailure> {
        let reader = sound_reader(path)?;
        let path = path.to_path_buf();
        Ok(SoundSource { reader, path, drop_frames: 0, sought: None, ended: false, _not_send: PhantomData })
    }

    /// Move to `ms` from the recording's start.
    pub fn seek(&mut self, ms: u64) -> Result<(), VideoEditFailure> {
        let reader = sound_reader(&self.path)?;
        let target = ms as i64 * 10_000;
        seek(&reader, target).map_err(failed_at(VideoEditStep::Sound))?;
        (self.reader, self.sought, self.drop_frames, self.ended) = (reader, Some(target), 0, false);
        Ok(())
    }

    /// Whether every packet has been read.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Append the next packet's samples to `into`, left then right; nothing
    /// at the end of the sound.
    pub fn read(&mut self, into: &mut Vec<i16>) -> Result<(), VideoEditFailure> {
        let ended = (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32;
        while !self.ended {
            let (mut flags, mut time) = (0u32, 0i64);
            let mut sample = None;
            // SAFETY: a synchronous read into locals that outlive the call.
            unsafe { self.reader.ReadSample(SOUND, 0, None, Some(&raw mut flags), Some(&raw mut time), Some(&raw mut sample)) }
                .map_err(failed_at(VideoEditStep::Sound))?;
            self.ended = flags & ended != 0;
            let Some(sample) = sample else { continue };
            if let Some(target) = self.sought.take() {
                self.drop_frames = (target - time).max(0) as u64 * u64::from(RATE) / 10_000_000;
            }
            let start = into.len();
            // SAFETY: the buffer is locked while its bytes are read, within
            // the length its lock gives, and unlocked after.
            unsafe {
                let buffer = sample.ConvertToContiguousBuffer().map_err(failed_at(VideoEditStep::Sound))?;
                let (mut bytes, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
                buffer.Lock(&raw mut bytes, None, Some(&raw mut length)).map_err(failed_at(VideoEditStep::Sound))?;
                let packet = std::slice::from_raw_parts(bytes, length as usize);
                into.extend(packet.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])));
                let _ = buffer.Unlock();
            }
            let frames = ((into.len() - start) / usize::from(CHANNELS)) as u64;
            let dropped = self.drop_frames.min(frames);
            into.drain(start..start + dropped as usize * usize::from(CHANNELS));
            self.drop_frames -= dropped;
            if into.len() > start {
                return Ok(());
            }
        }
        Ok(())
    }
}

/// A reader giving the sound of the file at `path` alone, as 48 kHz 16-bit
/// stereo.
fn sound_reader(path: &Path) -> Result<IMFSourceReader, VideoEditFailure> {
    pcm_reader(path).map_err(failed_at(VideoEditStep::Sound))
}

fn pcm_reader(path: &Path) -> windows::core::Result<IMFSourceReader> {
    let name = wide(path);
    // SAFETY: Media Foundation runs on this thread; the reader and the type
    // are made and used here, and the path is a NUL-terminated wide string
    // that outlives the call.
    unsafe {
        let reader = MFCreateSourceReaderFromURL(PCWSTR(name.as_ptr()), None)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(SOUND, true)?;
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        wanted.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
        wanted.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(CHANNELS))?;
        wanted.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        wanted.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, u32::from(BLOCK))?;
        wanted.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * u32::from(BLOCK))?;
        reader.SetCurrentMediaType(SOUND, None, &wanted)?;
        Ok(reader)
    }
}
