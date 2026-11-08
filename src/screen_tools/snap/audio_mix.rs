//! A recording's one sound track from its sources: the system's sound and
//! the microphone. Each source runs on its own device's clock and is laid on
//! the video's time by an `AudioFill` of its own, which already follows that
//! device's drift against the stamps and fills its silences, so every source
//! comes out as frames that run on from the file's start at 48 kHz. Laid
//! apart, a source that sends nothing while nothing plays never cuts into
//! one that sends all the time. The mix holds what each source has laid and
//! gives only the frames every source has reached, summed and held within
//! the 16-bit range, so a loud moment clips instead of wrapping round. At
//! the end a source that fell short is made up with silence. One source
//! comes out as it went in.

// -- Std Imports --
use std::collections::VecDeque;

// -- Crate Imports --
use super::audio_fill::{SOUND_CHANNELS, SoundBlock};
use super::sound_time::units_of;

/// The sound of every source, mixed into one track.
#[derive(Debug)]
pub struct AudioMix {
    /// Each source's samples laid and not yet mixed, left then right.
    waiting: Vec<VecDeque<i16>>,
    /// The frames the track holds.
    reached: i64,
}

impl AudioMix {
    /// A mix of `sources` sources, at least one.
    pub fn new(sources: usize) -> AudioMix {
        AudioMix { waiting: vec![VecDeque::new(); sources.max(1)], reached: 0 }
    }

    /// The block `source` laid: it runs on from its last.
    pub fn add(&mut self, source: usize, block: SoundBlock) {
        if let Some(waiting) = self.waiting.get_mut(source) {
            waiting.extend(block.samples);
        }
    }

    /// The frames every source has reached, mixed.
    pub fn take(&mut self) -> Option<SoundBlock> {
        let frames = self.waiting.iter().map(|samples| samples.len() / SOUND_CHANNELS).min()?;
        self.mix(frames)
    }

    /// Everything laid, mixed: a source that fell short is silence past its
    /// end.
    pub fn finish(&mut self) -> Option<SoundBlock> {
        let frames = self.waiting.iter().map(|samples| samples.len() / SOUND_CHANNELS).max()?;
        self.mix(frames)
    }

    /// Mix the next `frames` frames of every source.
    fn mix(&mut self, frames: usize) -> Option<SoundBlock> {
        if frames == 0 {
            return None;
        }
        let count = frames * SOUND_CHANNELS;
        let mut sums = vec![0i32; count];
        for waiting in &mut self.waiting {
            let taken = count.min(waiting.len());
            for (sum, sample) in sums.iter_mut().zip(waiting.drain(..taken)) {
                *sum += i32::from(sample);
            }
        }
        let samples = sums.into_iter().map(|sum| sum.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16).collect();
        let time = units_of(self.reached);
        self.reached += frames as i64;
        Some(SoundBlock { time, length: units_of(self.reached) - time, samples })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::audio_fill::{AudioFill, SoundBlock, SoundPacket};
    use super::super::sound_time::units_of;
    use super::AudioMix;

    /// 10 ms in clock units, and in frames.
    const TEN_MS: i64 = 100_000;
    const TEN_MS_FRAMES: usize = 480;

    /// A block of `frames` frames, every sample `value`, the time left to
    /// the mix.
    fn block(value: i16, frames: usize) -> SoundBlock {
        SoundBlock { time: 0, length: 0, samples: vec![value; frames * 2] }
    }

    /// A packet of `frames` heard at `at`, every sample `value`.
    fn steady(at: i64, value: i16, frames: usize) -> SoundPacket {
        SoundPacket { at, samples: vec![value; frames * 2] }
    }

    fn left(blocks: &[SoundBlock]) -> Vec<i16> {
        let mut reached = 0;
        for block in blocks {
            assert_eq!(block.time, reached, "each block starts where the last ended, the first at 0");
            reached += block.length;
        }
        blocks.iter().flat_map(|block| block.samples.iter().step_by(2).copied()).collect()
    }

    #[test]
    fn two_sources_are_summed_and_held_within_the_sample_range() {
        let mut mix = AudioMix::new(2);
        for (first, second, mixed) in [(1000, -300, 700), (30_000, 10_000, i16::MAX), (-30_000, -10_000, i16::MIN)] {
            mix.add(0, block(first, 4));
            mix.add(1, block(second, 4));
            let taken = mix.take().expect("both sources reached it");
            assert!(taken.samples.iter().all(|sample| *sample == mixed), "{first} + {second}: {:?}", taken.samples);
        }
    }

    #[test]
    fn only_the_frames_every_source_reached_are_given_and_the_end_makes_up_the_shorter_with_silence() {
        let mut mix = AudioMix::new(2);
        mix.add(0, block(5, 100));
        assert_eq!(mix.take(), None, "the second source has laid nothing yet");
        mix.add(1, block(7, 60));
        let first = mix.take().expect("60 frames");
        let rest = mix.finish().expect("the rest");
        let laid = left(&[first, rest]);
        assert_eq!(laid.len(), 100);
        assert!(laid[..60].iter().all(|sample| *sample == 12) && laid[60..].iter().all(|sample| *sample == 5));
        assert_eq!(mix.finish(), None, "nothing is given twice");
    }

    #[test]
    fn one_source_comes_out_as_it_went_in() {
        let mut mix = AudioMix::new(1);
        mix.add(0, SoundBlock { time: 0, length: units_of(3), samples: vec![1, 2, 3, 4, 5, 6] });
        let taken = mix.take().expect("laid");
        assert_eq!((taken.time, taken.length, taken.samples), (0, units_of(3), vec![1, 2, 3, 4, 5, 6]));
    }

    #[test]
    fn a_sound_heard_at_the_same_moment_by_both_sources_lands_on_the_same_frame() {
        let (mut system, mut microphone) = (AudioFill::new(), AudioFill::new());
        system.recorded(0, 30 * TEN_MS);
        microphone.recorded(0, 30 * TEN_MS);
        // The loopback sends nothing until something plays at 100 ms; the
        // microphone sends every 10 ms, its packets cut where it likes.
        system.push(steady(10 * TEN_MS, 100, TEN_MS_FRAMES));
        for index in 0..20 {
            let value = if index == 10 { 1000 } else { 0 };
            microphone.push(steady(index * TEN_MS, value, TEN_MS_FRAMES));
        }
        let mut mix = AudioMix::new(2);
        mix.add(0, system.finish().expect("laid"));
        mix.add(1, microphone.finish().expect("laid"));
        let laid = left(&[mix.finish().expect("mixed")]);
        assert_eq!(laid.len(), 30 * TEN_MS_FRAMES, "as long as the timeline");
        assert_eq!(laid.iter().position(|sample| *sample != 0), Some(10 * TEN_MS_FRAMES), "both at 100 ms");
        assert!(laid[10 * TEN_MS_FRAMES..11 * TEN_MS_FRAMES].iter().all(|sample| *sample == 1100), "summed frame for frame");
        assert!(laid[11 * TEN_MS_FRAMES..].iter().all(|sample| *sample == 0), "silence after, neither source counted twice");
    }

    #[test]
    fn ten_minutes_of_two_sources_on_cards_400_ppm_apart_stay_mixed_frame_for_frame() {
        let (mut slow, mut fast, mut mix) = (AudioFill::new(), AudioFill::new(), AudioMix::new(2));
        slow.recorded(0, 20_000_000_000);
        fast.recorded(0, 20_000_000_000);
        let (mut mixed, mut apart) = (0usize, 0usize);
        // Each card says 480 frames a packet; on the counter one sends a
        // packet every 10.002 ms, the other every 9.998 ms.
        let (mut slow_packets, mut fast_packets) = (0, 0);
        for step in 1..=60_000 {
            let now = step * TEN_MS;
            while slow_packets * 100_020 + TEN_MS <= now {
                slow.push(steady(slow_packets * 100_020, 1, TEN_MS_FRAMES));
                slow_packets += 1;
            }
            while fast_packets * 99_980 + TEN_MS <= now {
                fast.push(steady(fast_packets * 99_980, 2, TEN_MS_FRAMES));
                fast_packets += 1;
            }
            slow.take(now).into_iter().for_each(|block| mix.add(0, block));
            fast.take(now).into_iter().for_each(|block| mix.add(1, block));
            if let Some(block) = mix.take() {
                mixed += block.samples.len() / 2;
                apart += block.samples.iter().step_by(2).filter(|sample| **sample != 3).count();
            }
        }
        assert_eq!(apart, 0, "every frame holds both sources");
        let expected = 60_000 * TEN_MS_FRAMES;
        assert!(mixed.abs_diff(expected) <= 2 * TEN_MS_FRAMES, "{mixed} frames mixed of about {expected}");
    }
}
