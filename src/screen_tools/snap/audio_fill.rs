//! A recording's sound, laid on its video's time. The capture stamps each
//! packet with the moment its first frame was heard, on the recording's
//! clock; the video's timeline says which stretches of that clock the file
//! holds and where each lands in it, so a pause leaves the same stretch out
//! of both tracks. A packet is placed by its stamp, never by counting what
//! came before, so the tracks cannot drift apart however long it records.
//! The sound card's clock runs a little fast or slow against the clock the
//! stamps are read on, so the track slowly gains on its stamps or falls
//! behind them: once a packet lands more than 2 ms off, one of its frames is
//! dropped or said twice, which no ear hears, and the track is pulled back a
//! frame a packet. A packet more than 20 ms off is a real break: ahead, the
//! gap is filled with silence; behind, the packet is cut where it overlaps.
//! After silence, as at the start, every gap is such a break.
//! Loopback capture sends nothing while nothing plays, so a moment old
//! enough that its sound can no longer arrive is silence; the same fills the
//! moments lost while the capture opens again on another device. A mute
//! silences the sound heard after it, whenever that sound comes in. The
//! sound is laid as much later as the video's frames trail their ticks
//! (`sound_time`), one delay for the whole track; a track awaiting that
//! delay keeps its sound and lays nothing until it is fixed.

// -- Std Imports --
use std::collections::VecDeque;

// -- Crate Imports --
use super::laid_sound::LaidSound;
use super::sound_time::{frames_in, frames_reaching, units_of};

/// Samples in a frame: left and right.
pub const SOUND_CHANNELS: usize = 2;
/// How long after a moment its sound may still arrive, in 100-nanosecond
/// units: past it, a moment no packet covered is silence. Wide enough for a
/// capture thread kept waiting, short beside the file's fragments.
pub const SOUND_LATENESS: i64 = 5_000_000;

/// Sound the capture read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundPacket {
    /// When its first frame was heard, on the recording's clock.
    pub at: i64,
    /// Its frames, each left then right.
    pub samples: Vec<i16>,
}

impl SoundPacket {
    fn frames(&self) -> usize {
        self.samples.len() / SOUND_CHANNELS
    }
}

/// Sound to write: its time in the file and its length, in 100-nanosecond
/// units, and its frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundBlock {
    pub time: i64,
    pub length: i64,
    pub samples: Vec<i16>,
}

/// A stretch of the clock the file holds, from `from` to `to`, at file time
/// `clock - origin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    from: i64,
    to: i64,
    origin: i64,
}

impl Span {
    /// The file's frame for the moment `clock`.
    fn frame_at(&self, clock: i64) -> i64 {
        frames_in(clock - self.origin)
    }
}

/// The sound track being laid.
#[derive(Debug, Default)]
pub struct AudioFill {
    spans: Vec<Span>,
    /// The clock up to which the timeline said what the file holds: a
    /// stretch it recorded, or a pause.
    known: i64,
    pending: VecDeque<SoundPacket>,
    /// The track laid so far.
    laid: LaidSound,
    /// Each moment the sound was muted, or heard again, in order.
    mutes: Vec<(i64, bool)>,
    /// How much later than heard the sound is laid; none until it is fixed.
    delay: Option<i64>,
}

impl AudioFill {
    /// A track laid as heard.
    #[cfg(test)]
    pub fn new() -> AudioFill {
        AudioFill { delay: Some(0), ..AudioFill::default() }
    }

    /// A track that lays nothing until its delay is fixed.
    pub fn awaiting_delay() -> AudioFill {
        AudioFill::default()
    }

    /// The timeline holds the clock up to `reach` in the file, the file's
    /// time counted from `origin`. A new origin follows a pause: its stretch
    /// starts where the file's time left off.
    pub fn recorded(&mut self, origin: i64, reach: i64) {
        match self.spans.last_mut() {
            Some(last) if last.origin == origin => last.to = last.to.max(reach),
            Some(last) => {
                let from = last.to - last.origin + origin;
                self.spans.push(Span { from, to: reach.max(from), origin });
            }
            None => self.spans.push(Span { from: origin, to: reach, origin }),
        }
        self.known = self.known.max(reach);
    }

    /// The timeline passed the clock up to `reach` in a pause: none of it
    /// is in the file, and the sound heard in it is let go.
    pub fn paused(&mut self, reach: i64) {
        self.known = self.known.max(reach);
    }

    /// From the moment `clock` on, the sound is silenced, or heard again.
    pub fn mute(&mut self, clock: i64, muted: bool) {
        if self.mutes.last().is_some_and(|(_, was)| *was) != muted {
            self.mutes.push((clock, muted));
        }
    }

    /// Lay the sound `delay` later than it was heard, the sound waiting
    /// included. Only the first delay counts: it holds for the whole track.
    pub fn fix_delay(&mut self, delay: i64) {
        if self.delay.is_some() {
            return;
        }
        self.delay = Some(delay);
        self.pending.iter_mut().for_each(|packet| packet.at += delay);
    }

    pub fn push(&mut self, mut packet: SoundPacket) {
        if packet.frames() == 0 {
            return;
        }
        self.silence_muted(&mut packet);
        packet.at += self.delay.unwrap_or(0);
        self.pending.push_back(packet);
    }

    /// The sound laid by `now`: what the timeline has a place for, then
    /// silence up to the moment no packet can still arrive for. Before the
    /// first frame, sound too old to be in the file is let go; until the
    /// delay is fixed, the sound waits.
    pub fn take(&mut self, now: i64) -> Option<SoundBlock> {
        let horizon = now - SOUND_LATENESS;
        if self.spans.is_empty() {
            while self.pending.front().is_some_and(|packet| packet.at + units_of(packet.frames() as i64) <= horizon) {
                self.pending.pop_front();
            }
            return None;
        }
        self.delay?;
        self.place_known();
        self.fill_to(horizon);
        self.laid.block()
    }

    /// The rest, at the end: every packet the file has a place for, then
    /// silence to the end of the video. A delay never fixed is none.
    pub fn finish(&mut self) -> Option<SoundBlock> {
        self.fix_delay(0);
        self.place_known();
        self.pending.clear();
        self.fill_to(i64::MAX);
        self.laid.block()
    }

    /// Silence the frames of `packet` heard while muted.
    fn silence_muted(&self, packet: &mut SoundPacket) {
        let frames = packet.frames();
        let within = |clock: i64| (frames_reaching(clock - packet.at).max(0) as usize).min(frames);
        let mut silenced = Vec::new();
        for (index, (from, muted)) in self.mutes.iter().enumerate() {
            let last = self.mutes.get(index + 1).map_or(frames, |(to, _)| within(*to));
            if *muted && within(*from) < last {
                silenced.push(within(*from)..last);
            }
        }
        for frames in silenced {
            packet.samples[frames.start * SOUND_CHANNELS..frames.end * SOUND_CHANNELS].fill(0);
        }
    }

    /// Lay the packets, and the parts of packets, the timeline has spoken
    /// for; the rest waits.
    fn place_known(&mut self) {
        while let Some(packet) = self.pending.pop_front() {
            if packet.at >= self.known {
                self.pending.push_front(packet);
                return;
            }
            let frames = packet.frames();
            let known = (frames_reaching(self.known - packet.at).max(0) as usize).min(frames);
            self.place(&packet, known);
            if known < frames {
                let rest = SoundPacket {
                    at: packet.at + units_of(known as i64),
                    samples: packet.samples[known * SOUND_CHANNELS..].to_vec(),
                };
                self.pending.push_front(rest);
                return;
            }
        }
    }

    /// Lay the first `count` frames of `packet` wherever a recorded stretch
    /// holds them; frames in a pause or before the first frame are dropped.
    fn place(&mut self, packet: &SoundPacket, count: usize) {
        for index in 0..self.spans.len() {
            let span = self.spans[index];
            let within = |clock: i64| (frames_reaching(clock - packet.at).max(0) as usize).min(count);
            let (first, last) = (within(span.from), within(span.to));
            if first < last {
                let at = span.frame_at(packet.at) + first as i64;
                self.laid.lay(at, &packet.samples[first * SOUND_CHANNELS..last * SOUND_CHANNELS]);
            }
        }
    }

    /// Silence up to the file's frame for the moment `horizon`, held within
    /// what the timeline recorded.
    fn fill_to(&mut self, horizon: i64) {
        let Some(span) = self.spans.iter().rev().find(|span| span.from <= horizon) else {
            return;
        };
        let target = span.frame_at(horizon.min(span.to));
        if target > self.laid.reached() {
            self.laid.silence(target - self.laid.reached());
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::record_timeline::tick_time;
    use super::super::sound_time::{LONGEST_LAG, SEED_WINDOW, frames_in, units_of};
    use super::{AudioFill, SOUND_LATENESS, SoundBlock, SoundPacket};

    /// 10 ms in clock units, and in frames.
    const TEN_MS: i64 = 100_000;
    const TEN_MS_FRAMES: usize = 480;

    /// A packet of `frames` heard at `at`, each frame's samples its number
    /// from `first`.
    fn packet(at: i64, first: i16, frames: usize) -> SoundPacket {
        SoundPacket { at, samples: (0..frames as i16).flat_map(|frame| [first + frame, first + frame]).collect() }
    }

    /// A packet of `frames` heard at `at`, every sample 7.
    fn steady(at: i64, frames: usize) -> SoundPacket {
        SoundPacket { at, samples: vec![7; frames * 2] }
    }

    /// Every block's left samples, end to end, checking the blocks follow
    /// on.
    fn left(blocks: &[SoundBlock]) -> Vec<i16> {
        for pair in blocks.windows(2) {
            assert_eq!(pair[0].time + pair[0].length, pair[1].time, "each block starts where the last ended");
        }
        blocks.iter().flat_map(|block| block.samples.iter().step_by(2).copied()).collect()
    }

    #[test]
    fn sound_lands_at_its_time_in_the_file_and_nothing_before_the_first_frame_is_kept() {
        let mut fill = AudioFill::new();
        for index in 0..20 {
            fill.push(packet(index * TEN_MS, (index * 480) as i16, TEN_MS_FRAMES));
        }
        assert_eq!(fill.take(TEN_MS), None, "nothing before the first frame");
        fill.recorded(5 * TEN_MS, 15 * TEN_MS);
        let block = fill.take(15 * TEN_MS).expect("laid");
        assert_eq!((block.time, block.length), (0, 10 * TEN_MS));
        let laid = left(&[block]);
        assert_eq!(laid.len(), 10 * TEN_MS_FRAMES);
        assert_eq!(laid[0], 5 * 480, "the file starts with the sound heard at its first frame");
        assert_eq!(*laid.last().expect("frames"), 15 * 480 - 1);
    }

    #[test]
    fn a_gap_between_packets_is_filled_with_silence_and_the_sound_after_it_keeps_its_time() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 30 * TEN_MS);
        fill.push(packet(0, 1, TEN_MS_FRAMES));
        fill.push(packet(20 * TEN_MS, 1000, TEN_MS_FRAMES));
        let laid = left(&[fill.take(30 * TEN_MS).expect("laid")]);
        assert_eq!(laid[TEN_MS_FRAMES], 0, "silence after the first packet");
        assert_eq!(laid[20 * TEN_MS_FRAMES], 1000, "the second packet lands 200 ms in");
        assert!(laid[TEN_MS_FRAMES..20 * TEN_MS_FRAMES].iter().all(|sample| *sample == 0));
    }

    #[test]
    fn with_no_packet_at_all_the_track_is_silence_as_long_as_the_video() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        let early = fill.take(100 * TEN_MS).expect("silence");
        assert_eq!(early.length, units_of(frames_in(100 * TEN_MS - SOUND_LATENESS)), "only what can no longer arrive");
        let rest = fill.finish().expect("the rest");
        assert_eq!(rest.time + rest.length, 100 * TEN_MS, "silence to the video's end");
        assert!(left(&[early, rest]).iter().all(|sample| *sample == 0));
    }

    #[test]
    fn a_first_packet_10_ms_after_the_file_s_start_lands_on_its_time_with_no_frame_said_twice() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        for index in 0..10 {
            fill.push(packet((index + 1) * TEN_MS, (index * 480 + 1) as i16, TEN_MS_FRAMES));
        }
        let laid = left(&[fill.finish().expect("laid")]);
        assert!(laid[..TEN_MS_FRAMES].iter().all(|sample| *sample == 0), "10 ms of silence");
        let sound: Vec<i16> = (1..=4800).collect();
        assert_eq!(&laid[TEN_MS_FRAMES..TEN_MS_FRAMES + 4800], &sound[..], "then every frame once, no edit after");
    }

    #[test]
    fn a_packet_10_ms_early_after_silence_is_cut_by_exactly_those_10_ms() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        // Silence up to 100 ms: nothing heard there can still arrive.
        let silence = fill.take(10 * TEN_MS + SOUND_LATENESS).expect("silence");
        fill.push(packet(9 * TEN_MS, 0, 10 * TEN_MS_FRAMES));
        let laid = left(&[silence, fill.take(10 * TEN_MS + SOUND_LATENESS).expect("laid")]);
        assert!(laid[..10 * TEN_MS_FRAMES].iter().all(|sample| *sample == 0));
        let sound: Vec<i16> = (480..4800).collect();
        assert_eq!(&laid[10 * TEN_MS_FRAMES..], &sound[..], "its first 480 frames cut, the rest whole");
    }

    #[test]
    fn a_packet_a_little_off_follows_on_and_one_overlapping_is_cut_where_it_overlaps() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        fill.push(packet(0, 0, 10 * TEN_MS_FRAMES));
        fill.push(packet(10 * TEN_MS + 30_000, 4800, TEN_MS_FRAMES));
        fill.push(packet(5 * TEN_MS, 10_000, 10 * TEN_MS_FRAMES));
        let laid = left(&[fill.finish().expect("laid")]);
        assert_eq!(&laid[4800..4802], &[4800, 4800], "3 ms late: it follows on, its first frame said twice");
        assert_eq!(laid[5281], 10_000 + 2881, "50 ms in, 60 ms behind: its first 60 ms are cut");
    }

    /// The left samples of a 100 ms packet heard at 0, then one of
    /// `frames` heard `offset` after its end.
    fn second_packet_off_by(offset: i64, frames: usize) -> Vec<i16> {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        fill.push(steady(0, 10 * TEN_MS_FRAMES));
        fill.push(steady(10 * TEN_MS + offset, frames));
        left(&[fill.take(10 * TEN_MS).expect("laid")])
    }

    #[test]
    fn up_to_19_ms_off_a_packet_follows_on_and_21_ms_off_is_a_break() {
        let late = second_packet_off_by(190_000, 480);
        assert_eq!(late.len(), 4800 + 1 + 480, "19 ms late: one frame said twice");
        assert!(!late.contains(&0), "no silence");
        let broken = second_packet_off_by(210_000, 480);
        assert_eq!(broken.len(), 4800 + 1008 + 480, "21 ms late: 21 ms of silence");
        assert!(broken[4800..5808].iter().all(|sample| *sample == 0));
        assert_eq!(second_packet_off_by(-190_000, 480).len(), 4800 + 479, "19 ms early: one frame dropped");
        assert_eq!(second_packet_off_by(-210_000, 4800).len(), 4800 + 4800 - 1008, "21 ms early: 21 ms cut");
    }

    #[test]
    fn thirty_minutes_on_a_sound_card_200_ppm_slow_or_fast_stay_within_2_ms_with_no_silence() {
        for spacing in [100_020, 99_980] {
            let mut fill = AudioFill::new();
            fill.recorded(0, 20_000_000_000);
            let (mut zeros, mut longest_zeros) = (0, 0);
            for index in 0..180_000 {
                let at = index * spacing;
                fill.push(steady(at, TEN_MS_FRAMES));
                let block = fill.take(at + TEN_MS).expect("laid");
                let first_frame = fill.laid.reached() - TEN_MS_FRAMES as i64;
                assert!((frames_in(at) - first_frame).abs() <= 96, "packet {index} lands {} frames off", frames_in(at) - first_frame);
                for sample in block.samples.iter().step_by(2) {
                    zeros = if *sample == 0 { zeros + 1 } else { 0 };
                    longest_zeros = longest_zeros.max(zeros);
                }
            }
            assert!(longest_zeros <= 1, "spacing {spacing}: {longest_zeros} zero frames in a row");
        }
    }

    #[test]
    fn sound_arriving_450_ms_after_it_was_heard_is_laid_whole_and_550_ms_after_is_cut() {
        for (late, laid_frames) in [(4_500_000, 4800), (5_500_000, 2400)] {
            let mut fill = AudioFill::new();
            fill.recorded(0, 100 * TEN_MS);
            let now = 100 * TEN_MS;
            fill.take(now);
            fill.push(steady(now - late, 4800));
            let laid = left(&[fill.take(now).expect("laid")]);
            assert_eq!(laid.iter().filter(|sample| **sample == 7).count(), laid_frames, "{late}");
        }
    }

    #[test]
    fn a_pause_leaves_its_sound_out_and_the_file_s_time_runs_on() {
        let mut fill = AudioFill::new();
        for index in 0..40 {
            fill.push(packet(index * TEN_MS, (index * 10) as i16, TEN_MS_FRAMES));
        }
        fill.recorded(0, 10 * TEN_MS);
        fill.paused(30 * TEN_MS);
        fill.recorded(20 * TEN_MS, 40 * TEN_MS);
        let laid = left(&[fill.finish().expect("laid")]);
        assert_eq!(laid.len(), 20 * TEN_MS_FRAMES, "the 200 paused ms are left out");
        assert_eq!(laid[10 * TEN_MS_FRAMES - 1], 90 + 479, "the last frame before the pause");
        assert_eq!(laid[10 * TEN_MS_FRAMES], 300, "the first after it: heard at 300 ms");
    }

    #[test]
    fn a_long_pause_keeps_none_of_the_sound_heard_in_it() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 10 * TEN_MS);
        for index in 10..6000 {
            fill.push(steady(index * TEN_MS, TEN_MS_FRAMES));
            fill.paused((index + 1) * TEN_MS);
            fill.take((index + 1) * TEN_MS);
        }
        assert!(fill.pending.is_empty(), "{} packets kept", fill.pending.len());
        assert_eq!(fill.laid.reached(), 4800, "the file holds the 100 ms before the pause");
    }

    #[test]
    fn a_mute_silences_the_sound_heard_after_it_however_late_that_comes_in() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 100 * TEN_MS);
        fill.mute(15 * TEN_MS, true);
        fill.mute(25 * TEN_MS, false);
        for index in 10..30 {
            fill.push(steady(index * TEN_MS, TEN_MS_FRAMES));
        }
        let laid = left(&[fill.finish().expect("laid")]);
        let heard = |from: usize, to: usize| laid[from * 480..to * 480].iter().all(|sample| *sample == 7);
        assert!(heard(10, 15) && heard(25, 30), "before the mute and after it");
        assert!(laid[15 * 480..25 * 480].iter().all(|sample| *sample == 0), "heard while muted");
    }

    #[test]
    fn a_delay_lays_the_sound_later_in_the_file() {
        let mut fill = AudioFill::awaiting_delay();
        fill.recorded(0, 100 * TEN_MS);
        fill.fix_delay(2 * TEN_MS);
        fill.push(steady(10 * TEN_MS, TEN_MS_FRAMES));
        let laid = left(&[fill.finish().expect("laid")]);
        assert_eq!(laid.iter().position(|sample| *sample == 7), Some(12 * 480), "heard at 100 ms, laid at 120 ms");
    }

    #[test]
    fn a_fill_awaiting_its_delay_lays_nothing_then_lays_every_waiting_packet_with_it() {
        let mut fill = AudioFill::awaiting_delay();
        fill.recorded(0, 100 * TEN_MS);
        for index in 0..10 {
            fill.push(packet(index * TEN_MS, (index * 480) as i16, TEN_MS_FRAMES));
        }
        assert_eq!(fill.take(100 * TEN_MS), None, "nothing laid, not even silence");
        fill.fix_delay(3 * TEN_MS);
        fill.fix_delay(6 * TEN_MS);
        for index in 10..20 {
            fill.push(packet(index * TEN_MS, (index * 480) as i16, TEN_MS_FRAMES));
        }
        let laid = left(&[fill.finish().expect("laid")]);
        assert!(laid[..3 * TEN_MS_FRAMES].iter().all(|sample| *sample == 0), "30 ms later than heard");
        let sound: Vec<i16> = (0..9600).collect();
        assert_eq!(&laid[3 * TEN_MS_FRAMES..3 * TEN_MS_FRAMES + 9600], &sound[..], "frame for frame, the second delay ignored");
    }

    #[test]
    fn a_fill_whose_delay_is_never_fixed_lays_its_sound_as_heard_at_the_end() {
        let mut fill = AudioFill::awaiting_delay();
        fill.recorded(0, 100 * TEN_MS);
        fill.push(steady(10 * TEN_MS, TEN_MS_FRAMES));
        let laid = left(&[fill.finish().expect("laid")]);
        assert_eq!(laid.iter().position(|sample| *sample == 7), Some(10 * 480));
    }

    #[test]
    fn a_mute_while_the_delay_is_awaited_silences_exactly_the_muted_sound_once_laid() {
        let mut fill = AudioFill::awaiting_delay();
        fill.recorded(0, 100 * TEN_MS);
        fill.mute(15 * TEN_MS, true);
        fill.mute(25 * TEN_MS, false);
        for index in 10..30 {
            fill.push(steady(index * TEN_MS, TEN_MS_FRAMES));
        }
        assert_eq!(fill.take(100 * TEN_MS), None, "held");
        fill.fix_delay(2 * TEN_MS);
        let laid = left(&[fill.finish().expect("laid")]);
        let heard = |from: usize, to: usize| laid[from * 480..to * 480].iter().all(|sample| *sample == 7);
        assert!(heard(12, 17) && heard(27, 32), "before the mute and after it, 20 ms later");
        assert!(laid[17 * 480..27 * 480].iter().all(|sample| *sample == 0), "heard while muted");
    }

    #[test]
    fn sound_held_for_the_lag_until_one_tick_past_the_window_is_never_late_enough_to_be_silenced() {
        // The delay is fixed at the first tick past the window; sound laid up
        // to that much later must still be within reach of the lateness.
        assert!(SEED_WINDOW + tick_time(1) + LONGEST_LAG < SOUND_LATENESS);
    }

    #[test]
    fn sound_past_what_the_timeline_has_spoken_for_waits_for_it() {
        let mut fill = AudioFill::new();
        fill.recorded(0, 5 * TEN_MS);
        fill.push(packet(0, 0, 10 * TEN_MS_FRAMES));
        let first = fill.take(5 * TEN_MS).expect("laid");
        assert_eq!(first.length, 5 * TEN_MS, "only up to the timeline's reach");
        fill.recorded(0, 10 * TEN_MS);
        let second = fill.take(10 * TEN_MS).expect("laid");
        let laid = left(&[first, second]);
        assert_eq!(laid, (0..4800).collect::<Vec<i16>>(), "the waiting half follows on, frame for frame");
    }
}
