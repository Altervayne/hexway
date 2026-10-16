//! The section decoders against a few thousand hostile inputs: valid
//! payloads with words, half words and bytes changed, cut, grown and
//! shuffled, and plain noise, from a fixed seed so every run is the same.
//! None may panic, whatever it decodes to.

use crate::tray::{decode_buttons, decode_image_list, description_of, section_data};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The inputs made, and the noise among them.
const ROUNDS: u32 = 4000;
const NOISE_EVERY: u32 = 10;

/// A small xorshift: the same inputs on every run.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }
}

fn buttons(count: u32) -> Vec<u8> {
    let mut bytes = count.to_le_bytes().to_vec();
    for id in 0..count {
        for word in [0xF, id, 0, 0] {
            bytes.extend(u32::to_le_bytes(word));
        }
        let mut units: Vec<u16> = "tip".encode_utf16().collect();
        units.resize(260, 0);
        bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        bytes.extend(3u32.to_le_bytes());
    }
    bytes
}

fn image_list(count: u16, side: u16, columns: u32) -> Vec<u8> {
    let rows = u32::from(count).div_ceil(columns).max(1);
    let (width, height) = (columns * u32::from(side), rows * u32::from(side));
    let mut stream = b"IL".to_vec();
    for half in [0x0101u16, count, count, 4, side, side] {
        stream.extend(half.to_le_bytes());
    }
    stream.extend([0xFF; 4]);
    stream.extend(0x21u16.to_le_bytes());
    stream.extend([0xFF; 8]);
    let pixels = width * height * 4;
    stream.extend(b"BM");
    stream.extend((54 + pixels).to_le_bytes());
    stream.extend([0; 4]);
    stream.extend(54u32.to_le_bytes());
    stream.extend(40u32.to_le_bytes());
    stream.extend((width as i32).to_le_bytes());
    stream.extend((height as i32).to_le_bytes());
    stream.extend(1u16.to_le_bytes());
    stream.extend(32u16.to_le_bytes());
    stream.extend([0; 24]);
    stream.extend(std::iter::repeat_n(0x80u8, pixels as usize));
    stream.extend([0xAA; 32]);
    let mut data = (stream.len() as u32).to_le_bytes().to_vec();
    data.extend(stream);
    data
}

fn description(text: &str) -> Vec<u8> {
    let mut bytes = vec![0u8; 16];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes.extend([0, 0]);
    bytes
}

/// `seed` with up to eight changes of the kinds that reach a decoder's
/// bounds: a byte, a word or a half word set to an edge value, a cut, an
/// added tail, a byte taken out or put in.
fn changed(noise: &mut Noise, seed: &[u8]) -> Vec<u8> {
    let mut bytes = seed.to_vec();
    for _ in 0..1 + noise.below(8) {
        match noise.below(7) {
            0 if !bytes.is_empty() => {
                let at = noise.below(bytes.len());
                bytes[at] = noise.next() as u8;
            }
            1 if bytes.len() >= 4 => {
                let at = noise.below(bytes.len() - 3);
                let edges = [0u32, 1, 7, 8, 0xFFFF, 0x7FFF_FFFF, 0x8000_0000, u32::MAX, 4096, 4097, 256, 257];
                bytes[at..at + 4].copy_from_slice(&edges[noise.below(edges.len())].to_le_bytes());
            }
            2 if bytes.len() >= 2 => {
                let at = noise.below(bytes.len() - 1);
                let edges = [0u16, 1, 0x0101, 0xFFFF, 32, 24, 256, 257, 64, 65];
                bytes[at..at + 2].copy_from_slice(&edges[noise.below(edges.len())].to_le_bytes());
            }
            3 => bytes.truncate(noise.below(bytes.len() + 1)),
            4 => {
                let more = noise.below(64);
                bytes.extend((0..more).map(|_| noise.next() as u8));
            }
            5 if bytes.len() > 4 => {
                let at = noise.below(bytes.len());
                bytes.remove(at);
            }
            _ => {
                let at = noise.below(bytes.len() + 1);
                bytes.insert(at, noise.next() as u8);
            }
        }
    }
    bytes
}

#[test]
fn no_hostile_section_makes_a_decoder_panic() {
    let seeds = [buttons(3), buttons(7), image_list(6, 16, 4), image_list(1, 64, 1), image_list(20, 16, 8), description("3 unread")];
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let mut panicked = Vec::new();
    for round in 0..ROUNDS {
        let input: Vec<u8> = if round % NOISE_EVERY == 0 {
            let length = noise.below(2048);
            (0..length).map(|_| noise.next() as u8).collect()
        } else {
            let seed = &seeds[noise.below(seeds.len())];
            changed(&mut noise, seed)
        };
        let decoded = catch_unwind(AssertUnwindSafe(|| {
            let _ = decode_buttons(&input);
            let _ = decode_image_list(&input);
            let _ = description_of(&input);
            let _ = section_data(&input);
        }));
        if decoded.is_err() {
            panicked.push(round);
        }
    }
    assert!(panicked.is_empty(), "rounds that panicked: {panicked:?}");
}
