//! A recording's sound cut to the runs an export keeps. A tick of the
//! recorder's grid is 1600 frames of sound at 48 kHz, so each run's sound
//! starts and ends on a frame boundary exactly where its video does, and
//! the pieces are laid end to end on the output as the video's runs are.
//! The sound is cut as it is read, a packet at a time, never held whole:
//! the reader starts a piece a little before its first frame (it seeks to
//! the millisecond), and what comes before that frame is dropped. Each side
//! of a join fades over 5 ms, so a cut never clicks; the output's own start
//! and end do not. A source whose sound ends early is filled with silence
//! to the piece's end, so the next piece still lands on its tick.

// -- Crate Imports --
use super::export_plan::TickRun;
use crate::screen_tools::snap::audio_fill::{SOUND_CHANNELS, SoundBlock};
use crate::screen_tools::snap::record_timeline::FRAMES_PER_SECOND;
use crate::screen_tools::snap::sound_time::{SOUND_RATE, units_of};

/// Frames of sound in a tick of the grid.
const FRAMES_PER_TICK: u64 = (SOUND_RATE / FRAMES_PER_SECOND) as u64;
/// Frames that fade on each side of a join: 5 ms.
const FADE_FRAMES: u64 = (SOUND_RATE / 200) as u64;
const FRAMES_PER_MS: u64 = (SOUND_RATE / 1000) as u64;

/// One run's sound: `frames` frames of the source from frame `first`, laid
/// on the output from frame `output`, faded in or out where it meets
/// another piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundPiece {
    pub first: u64,
    pub frames: u64,
    pub output: u64,
    pub fade_in: bool,
    pub fade_out: bool,
}

impl SoundPiece {
    /// The millisecond of the source to seek the sound to, and the frame
    /// that millisecond starts on: at or before the piece's first.
    pub fn seek_point(&self) -> (u64, u64) {
        let ms = self.first / FRAMES_PER_MS;
        (ms, ms * FRAMES_PER_MS)
    }
}

/// The sound pieces of `runs`, in order.
pub fn sound_pieces(runs: &[TickRun]) -> Vec<SoundPiece> {
    let mut output = 0;
    let last = runs.len().saturating_sub(1);
    runs.iter()
        .enumerate()
        .map(|(index, run)| {
            let frames = (run.end - run.first) * FRAMES_PER_TICK;
            let piece = SoundPiece { first: run.first * FRAMES_PER_TICK, frames, output, fade_in: index > 0, fade_out: index < last };
            output += frames;
            piece
        })
        .collect()
}

/// One piece cut from the sound read from a source frame at or before its
/// first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceCut {
    piece: SoundPiece,
    /// Frames still to drop before the piece's first.
    skip: u64,
    /// Frames of the piece given so far.
    taken: u64,
}

impl PieceCut {
    /// `piece`, cut from sound read from source frame `from`.
    pub fn new(piece: SoundPiece, from: u64) -> PieceCut {
        PieceCut { piece, skip: piece.first.saturating_sub(from), taken: 0 }
    }

    /// Whether every frame of the piece has been given.
    pub fn is_done(&self) -> bool {
        self.taken >= self.piece.frames
    }

    /// The output time given up to, in 100-nanosecond units.
    pub fn given_to(&self) -> i64 {
        units_of((self.piece.output + self.taken) as i64)
    }

    /// The frames of `packet`, left then right, that the piece keeps, faded
    /// at its joins and placed on the output; none when it keeps none.
    pub fn take(&mut self, packet: &[i16]) -> Option<SoundBlock> {
        let frames = (packet.len() / SOUND_CHANNELS) as u64;
        let skipped = self.skip.min(frames);
        self.skip -= skipped;
        let kept = (frames - skipped).min(self.piece.frames - self.taken);
        let start = skipped as usize * SOUND_CHANNELS;
        self.give(&packet[start..start + kept as usize * SOUND_CHANNELS])
    }

    /// Silence for the rest of the piece, when the source's sound ended
    /// before it; none when nothing is left.
    pub fn rest(&mut self) -> Option<SoundBlock> {
        let left = (self.piece.frames - self.taken) as usize;
        self.give(&vec![0; left * SOUND_CHANNELS])
    }

    fn give(&mut self, samples: &[i16]) -> Option<SoundBlock> {
        if samples.is_empty() {
            return None;
        }
        let first = self.taken;
        let samples = samples
            .chunks_exact(SOUND_CHANNELS)
            .enumerate()
            .flat_map(|(index, frame)| {
                let gain = self.gain(first + index as u64);
                frame.iter().map(move |sample| (f32::from(*sample) * gain).round() as i16)
            })
            .collect::<Vec<i16>>();
        let start = self.given_to();
        self.taken += (samples.len() / SOUND_CHANNELS) as u64;
        Some(SoundBlock { time: start, length: self.given_to() - start, samples })
    }

    /// How loud frame `index` of the piece is kept, from 0 to 1.
    fn gain(&self, index: u64) -> f32 {
        let ramp = |from_edge: u64| (from_edge as f32 + 0.5) / FADE_FRAMES as f32;
        let mut gain = 1.0f32;
        if self.piece.fade_in && index < FADE_FRAMES {
            gain *= ramp(index);
        }
        let to_end = self.piece.frames.saturating_sub(index + 1);
        if self.piece.fade_out && to_end < FADE_FRAMES {
            gain *= ramp(to_end);
        }
        gain
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FADE_FRAMES, PieceCut, SoundPiece, sound_pieces};
    use crate::screen_tools::snap::audio_fill::SoundBlock;
    use crate::screen_tools::snap::video::export_plan::TickRun;

    const LOUD: i16 = 10_000;

    fn runs() -> Vec<TickRun> {
        vec![TickRun { first: 0, end: 30 }, TickRun { first: 61, end: 91 }]
    }

    /// Cut `piece` from `frames` frames of steady sound read from `from`, in
    /// packets of `packet` frames, then the silence after them.
    fn cut(piece: SoundPiece, from: u64, frames: usize, packet: usize) -> Vec<i16> {
        let source = vec![LOUD; frames * 2];
        let mut cut = PieceCut::new(piece, from);
        let mut blocks: Vec<SoundBlock> = Vec::new();
        for chunk in source.chunks(packet * 2) {
            if cut.is_done() {
                break;
            }
            blocks.extend(cut.take(chunk));
        }
        blocks.extend(cut.rest());
        for pair in blocks.windows(2) {
            assert_eq!(pair[0].time + pair[0].length, pair[1].time, "the blocks follow one another");
        }
        blocks.into_iter().flat_map(|block| block.samples).collect()
    }

    #[test]
    fn each_run_s_sound_is_its_ticks_of_frames_laid_end_to_end() {
        let pieces = sound_pieces(&runs());
        assert_eq!(pieces[0], SoundPiece { first: 0, frames: 48_000, output: 0, fade_in: false, fade_out: true });
        assert_eq!(pieces[1], SoundPiece { first: 61 * 1600, frames: 48_000, output: 48_000, fade_in: true, fade_out: false });
        assert_eq!(pieces[1].seek_point(), (2033, 2033 * 48), "a millisecond at or before the piece's first frame");
        assert!(pieces[1].seek_point().1 <= pieces[1].first);
        assert!(sound_pieces(&[]).is_empty());
    }

    #[test]
    fn the_cut_is_the_piece_s_length_whatever_the_packets_and_where_the_read_starts() {
        let piece = sound_pieces(&runs())[1];
        let from = piece.seek_point().1;
        for packet in [1, 441, 1024, 100_000] {
            let samples = cut(piece, from, 60_000, packet);
            assert_eq!(samples.len(), 48_000 * 2, "packets of {packet}");
        }
        assert_eq!(piece.first - from, 16, "the read starts 16 frames early");
        let early = PieceCut::new(piece, from).take(&[LOUD; 2 * 16]);
        assert_eq!(early, None, "the frames before the piece's first are dropped");
    }

    #[test]
    fn a_join_fades_out_then_in_and_the_middle_is_untouched() {
        let pieces = sound_pieces(&runs());
        let first = cut(pieces[0], 0, 60_000, 1024);
        let second = cut(pieces[1], pieces[1].seek_point().1, 60_000, 1024);
        assert_eq!(first[0], LOUD, "the output's start does not fade");
        assert!(first[first.len() - 1].abs() < LOUD / 100, "the end of the first piece fades out");
        assert!(second[0].abs() < LOUD / 100, "the next one fades in");
        assert_eq!(second[second.len() - 1], LOUD, "the output's end does not fade");
        let ramp = &second[..FADE_FRAMES as usize * 2];
        assert!(ramp.windows(2).all(|pair| pair[0] <= pair[1]), "the fade rises steadily");
        assert_eq!(second[FADE_FRAMES as usize * 2], LOUD, "5 ms in, the sound is whole");
    }

    #[test]
    fn a_sound_that_ends_early_is_filled_with_silence_to_the_piece_s_end() {
        let piece = sound_pieces(&runs())[0];
        let samples = cut(piece, 0, 30_000, 1024);
        assert_eq!(samples.len(), 48_000 * 2);
        assert!(samples[60_000..].iter().all(|sample| *sample == 0));
        let mut done = PieceCut::new(piece, 0);
        done.take(&vec![LOUD; 48_000 * 2]);
        assert!(done.is_done() && done.rest().is_none() && done.given_to() == 10_000_000);
    }
}
