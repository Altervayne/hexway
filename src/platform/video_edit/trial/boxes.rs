//! A clip's MP4 boxes, read as the file stores them: the movie's and each
//! track's declared length, the fragment defaults (`trex`), every track run
//! of every fragment (its start from `tfdt`, its samples and their summed
//! length, and the jump from where the track's previous run ended), and the
//! indexes (`sidx`, and every `tfra` entry as its time, its `moof`'s offset
//! and its fragment, run and sample numbers). A plain MP4's tracks give
//! their summed sample lengths (`stts`) instead. The file is read with the
//! standard library alone.

// -- Std Imports --
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

// -- Crate Imports --
use super::{clips, measure};

/// The gate the box lines are printed under.
const GATE: &str = "boxes";
/// The boxes walked into rather than read whole.
const CONTAINERS: [&[u8; 4]; 10] = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"mvex", b"moof", b"traf", b"mfra", b"edts"];
/// The largest leaf box read whole; a larger one is only named.
const LEAF_MOST: u64 = 1 << 24;
/// The composition offsets a run line shows, its first samples'.
const OFFSETS_SHOWN: usize = 6;

/// Prints, per clip, a line per box of interest and per track run, then a
/// summary of each track's runs.
#[test]
#[ignore = "reads the boxes of the clips named by the HEXWAY_TRIAL variables; run by hand"]
fn boxes_say_where_each_fragment_starts() {
    for clip in clips(GATE, &["1080", "4k", "partial"]) {
        print_boxes(clip.label, &clip.path);
    }
}

/// Prints the boxes of the file at `path` under `label`, then a summary of
/// each track's runs.
pub(super) fn print_boxes(label: &'static str, path: &Path) {
    let mut walk = Walk { label, ..Walk::default() };
    let read = File::open(path).and_then(|mut file| {
        let end = file.metadata()?.len();
        walk.boxes(&mut file, (0, end))
    });
    if let Err(error) = read {
        measure(GATE, label, &format!("failed={error}"));
    }
    for track in &walk.tracks {
        measure(
            GATE,
            label,
            &format!(
                "summary track={} kind={} scale={} runs={} samples={} end_ms={} jumps={} jump_total_ms={}",
                track.id,
                track.kind,
                track.scale,
                track.runs,
                track.samples,
                ms(track.next, track.scale),
                track.jumps,
                ms(track.jump_total, track.scale)
            ),
        );
    }
}

/// What is known of one track.
#[derive(Default)]
struct Track {
    id: u32,
    kind: String,
    scale: u32,
    /// The sample length its fragments default to, from `trex`.
    default_length: u32,
    runs: u32,
    samples: u64,
    /// Where its last run ended, in its own units.
    next: i64,
    jumps: u32,
    jump_total: i64,
}

/// The walk's state through one file.
#[derive(Default)]
struct Walk {
    label: &'static str,
    tracks: Vec<Track>,
    /// The track whose `trak` or `traf` is being read.
    current: usize,
    /// The current fragment's sample length default and start, in the
    /// track's units.
    fragment: (u32, i64),
    fragments: u32,
    /// Where the current fragment's `moof` starts in the file.
    moof_at: u64,
}

/// `value` in `scale` units a second, in milliseconds.
fn ms(value: i64, scale: u32) -> i64 {
    value * 1000 / i64::from(scale.max(1))
}

/// The big-endian number `width` bytes long at `at`; 0 past the end.
fn number(bytes: &[u8], at: usize, width: usize) -> u64 {
    bytes.get(at..at + width).map_or(0, |part| part.iter().fold(0, |value, &byte| (value << 8) | u64::from(byte)))
}

/// A full box's version, and the numbers after its header: 64-bit wide in
/// version 1, else 32.
fn wide(bytes: &[u8]) -> (bool, usize) {
    (bytes.first() == Some(&1), if bytes.first() == Some(&1) { 8 } else { 4 })
}

impl Walk {
    fn boxes(&mut self, file: &mut File, (start, end): (u64, u64)) -> io::Result<()> {
        let mut at = start;
        while at + 8 <= end {
            file.seek(SeekFrom::Start(at))?;
            let mut head = [0u8; 8];
            file.read_exact(&mut head)?;
            let (mut size, kind) = (number(&head, 0, 4), [head[4], head[5], head[6], head[7]]);
            let mut header = 8;
            if size == 1 {
                let mut large = [0u8; 8];
                file.read_exact(&mut large)?;
                (size, header) = (number(&large, 0, 8), 16);
            } else if size == 0 {
                size = end - at;
            }
            if size < header || at + size > end {
                measure(GATE, self.label, &format!("cut box={} at={at} size={size} end={end}", String::from_utf8_lossy(&kind)));
                return Ok(());
            }
            if &kind == b"moof" {
                self.moof_at = at;
            }
            if CONTAINERS.contains(&&kind) {
                self.boxes(file, (at + header, at + size))?;
            } else if size - header <= LEAF_MOST && &kind != b"mdat" {
                let mut body = vec![0u8; (size - header) as usize];
                file.read_exact(&mut body)?;
                self.leaf(&kind, &body);
            }
            at += size;
        }
        Ok(())
    }

    fn track(&mut self, id: u32) -> usize {
        match self.tracks.iter().position(|track| track.id == id) {
            Some(index) => index,
            None => {
                self.tracks.push(Track { id, ..Track::default() });
                self.tracks.len() - 1
            }
        }
    }

    fn leaf(&mut self, kind: &[u8; 4], body: &[u8]) {
        let (long, step) = wide(body);
        let line = match kind {
            b"mvhd" => {
                let scale = number(body, 4 + 2 * step, 4);
                format!("mvhd scale={scale} duration_ms={}", ms(number(body, 8 + 2 * step, step) as i64, scale as u32))
            }
            b"mehd" => format!("mehd fragment_duration={} (movie units)", number(body, 4, step)),
            b"tkhd" => {
                self.current = self.track(number(body, 4 + 2 * step, 4) as u32);
                format!("tkhd track={} duration={} (movie units)", self.tracks[self.current].id, number(body, 12 + 2 * step, step))
            }
            b"mdhd" => {
                let (scale, duration) = (number(body, 4 + 2 * step, 4) as u32, number(body, 8 + 2 * step, step) as i64);
                self.tracks[self.current].scale = scale;
                format!("mdhd track={} scale={scale} duration_ms={}", self.tracks[self.current].id, ms(duration, scale))
            }
            b"hdlr" => {
                self.tracks[self.current].kind = String::from_utf8_lossy(body.get(8..12).unwrap_or_default()).into_owned();
                return;
            }
            b"elst" => {
                let raw = number(body, 8 + step, step);
                let media_time = if long { raw as i64 } else { i64::from(raw as u32 as i32) };
                format!("elst entries={} first_duration={} first_media_time={media_time}", number(body, 4, 4), number(body, 8, step))
            }
            b"stts" => {
                let entries = number(body, 4, 4) as usize;
                let (count, total) = (0..entries).fold((0, 0), |(count, total), entry| {
                    let (samples, length) = (number(body, 8 + entry * 8, 4), number(body, 12 + entry * 8, 4));
                    (count + samples, total + samples * length)
                });
                let track = &self.tracks[self.current];
                format!("stts track={} samples={count} span_ms={}", track.id, ms(total as i64, track.scale))
            }
            b"trex" => {
                let index = self.track(number(body, 4, 4) as u32);
                self.tracks[index].default_length = number(body, 12, 4) as u32;
                format!("trex track={} default_length={}", self.tracks[index].id, self.tracks[index].default_length)
            }
            b"mfhd" => {
                self.fragments += 1;
                return;
            }
            b"tfhd" => {
                let flags = number(body, 1, 3);
                self.current = self.track(number(body, 4, 4) as u32);
                let at = 8 + if flags & 0x1 != 0 { 8 } else { 0 } + if flags & 0x2 != 0 { 4 } else { 0 };
                let length =
                    if flags & 0x8 != 0 { number(body, at, 4) as u32 } else { self.tracks[self.current].default_length };
                self.fragment = (length, self.tracks[self.current].next);
                return;
            }
            b"tfdt" => {
                self.fragment.1 = number(body, 4, step) as i64;
                return;
            }
            b"trun" => self.run(body),
            b"sidx" => {
                let (scale, earliest) = (number(body, 8, 4), number(body, 12, step));
                format!("sidx scale={scale} earliest={earliest} references={}", number(body, 14 + 2 * step, 2))
            }
            b"tfra" => {
                let (track, sizes, entries) = (number(body, 4, 4), number(body, 8, 4), number(body, 12, 4) as usize);
                let width = |shift: u64| ((sizes >> shift) & 3) as usize + 1;
                let numbers = width(4) + width(2) + width(0);
                let entry = |index: usize| {
                    let at = 16 + index * (2 * step + numbers);
                    let (traf_at, run_at) = (at + 2 * step, at + 2 * step + width(4));
                    format!(
                        "{}@{}/{}/{}/{}",
                        number(body, at, step),
                        number(body, at + step, step),
                        number(body, traf_at, width(4)),
                        number(body, run_at, width(2)),
                        number(body, run_at + width(2), width(0))
                    )
                };
                let all: Vec<String> = (0..entries).map(entry).collect();
                format!("tfra track={track} entries={entries} time@moof/traf/run/sample {}", all.join(" "))
            }
            _ => return,
        };
        measure(GATE, self.label, &line);
    }

    /// A track run: its samples' lengths summed from the run, or the
    /// fragment's default, and where it starts against where the track's
    /// last run ended.
    fn run(&mut self, body: &[u8]) -> String {
        let (version, flags, count) = (body.first().copied().unwrap_or(0), number(body, 1, 3), number(body, 4, 4));
        let mut at = 8 + if flags & 0x1 != 0 { 4 } else { 0 } + if flags & 0x4 != 0 { 4 } else { 0 };
        let fields = [0x100, 0x200, 0x400, 0x800].iter().filter(|&&flag| flags & flag != 0).count();
        let (mut span, mut offsets) = (0i64, Vec::new());
        for _ in 0..count {
            let mut field = at;
            let length = if flags & 0x100 != 0 {
                field += 4;
                number(body, at, 4) as i64
            } else {
                i64::from(self.fragment.0)
            };
            field += if flags & 0x200 != 0 { 4 } else { 0 } + if flags & 0x400 != 0 { 4 } else { 0 };
            if flags & 0x800 != 0 && offsets.len() < OFFSETS_SHOWN {
                let raw = number(body, field, 4) as u32;
                offsets.push(if version == 1 { i64::from(raw as i32) } else { i64::from(raw) }.to_string());
            }
            span += length;
            at += fields * 4;
        }
        let (base, track) = (self.fragment.1, &mut self.tracks[self.current]);
        let jump = if track.runs == 0 { 0 } else { base - track.next };
        if jump != 0 {
            (track.jumps, track.jump_total) = (track.jumps + 1, track.jump_total + jump);
        }
        (track.runs, track.samples, track.next) = (track.runs + 1, track.samples + count, base + span);
        self.fragment.1 = base + span;
        format!(
            "run fragment={} moof_at={} track={} kind={} start={base} start_ms={} samples={count} span_ms={} jump_ms={} \
             version={version} offsets={}",
            self.fragments,
            self.moof_at,
            track.id,
            track.kind,
            ms(base, track.scale),
            ms(span, track.scale),
            ms(jump, track.scale),
            if offsets.is_empty() { "none".to_owned() } else { offsets.join(",") }
        )
    }
}
