//! The sound frames written so far, and how a packet is laid after them.
//! A packet lands where its time says; how far that is from where the track
//! has reached decides how it is laid. Within 2 ms it is laid as it is. A
//! little off, a frame is said twice or dropped, and the track is pulled
//! back a frame a packet, which no ear hears. Past 20 ms is a real break:
//! ahead, the gap is filled with silence; behind, the packet is cut where it
//! overlaps. Where the track ends on silence laid for want of sound, as at
//! its start, no sound runs on to be kept whole, so any gap is a break.
//! Which packets there are and when is `audio_fill`'s business.

// -- Crate Imports --
use super::audio_fill::{SOUND_CHANNELS, SoundBlock};
use super::sound_time::units_of;

/// How far, in frames, a packet may land from where the track has reached
/// and still be laid as it is: 2 ms.
const ON_TIME: i64 = 96;
/// How far, in frames, a packet may land from where the track has reached
/// and still follow on: 20 ms. Past it is a break.
const FOLLOW_ON: i64 = 960;

/// The track laid so far.
#[derive(Debug, Default)]
pub(super) struct LaidSound {
    /// The frames the track holds.
    reached: i64,
    /// The frames laid since the last block was taken.
    laid: Vec<i16>,
    /// Whether the track ends on sound a packet brought, not on silence.
    sounding: bool,
}

impl LaidSound {
    /// The frames the track holds.
    pub(super) fn reached(&self) -> i64 {
        self.reached
    }

    /// Lay `samples` meant for the file's frame `at`: as they are when on
    /// time, a frame said twice or dropped when a little off, after silence
    /// or cut when off by a break.
    pub(super) fn lay(&mut self, at: i64, samples: &[i16]) {
        let frames = (samples.len() / SOUND_CHANNELS) as i64;
        let gap = at - self.reached;
        let break_off = !self.sounding || gap.abs() > FOLLOW_ON;
        if break_off && gap > 0 {
            self.silence(gap);
        } else if gap > ON_TIME && frames > 0 {
            self.laid.extend_from_slice(&samples[..SOUND_CHANNELS]);
            self.reached += 1;
        }
        let cut = match gap {
            gap if break_off && gap < 0 => -gap,
            gap if gap < -ON_TIME => 1,
            _ => 0,
        };
        if cut >= frames {
            return;
        }
        self.laid.extend_from_slice(&samples[cut as usize * SOUND_CHANNELS..]);
        self.reached += frames - cut;
        self.sounding = true;
    }

    pub(super) fn silence(&mut self, frames: i64) {
        self.laid.resize(self.laid.len() + frames as usize * SOUND_CHANNELS, 0);
        self.reached += frames;
        self.sounding = false;
    }

    /// The frames laid since the last block, as a block at their time.
    pub(super) fn block(&mut self) -> Option<SoundBlock> {
        if self.laid.is_empty() {
            return None;
        }
        let start = self.reached - (self.laid.len() / SOUND_CHANNELS) as i64;
        let time = units_of(start);
        Some(SoundBlock { time, length: units_of(self.reached) - time, samples: std::mem::take(&mut self.laid) })
    }
}
