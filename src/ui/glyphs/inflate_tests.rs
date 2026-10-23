//! A small deflate reader for the icon file's test, which reads the icon's
//! PNG frame without an image crate: stored, fixed and dynamic blocks, as
//! the format defines them, with a test of its own.

/// The deflate stream's bits, least significant first.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> usize {
        (0..count).fold(0, |value, index| {
            let bit = (self.bytes[self.at / 8] >> (self.at % 8)) & 1;
            self.at += 1;
            value | usize::from(bit) << index
        })
    }
}

/// A canonical Huffman code: how many codes each length has, and the
/// symbols in code order.
struct Code {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Code {
    fn of(lengths: &[usize]) -> Code {
        let mut counts = [0; 16];
        lengths.iter().for_each(|length| counts[*length] += 1);
        counts[0] = 0;
        let symbols = (1..16).flat_map(|length| (0..lengths.len()).filter(move |symbol| lengths[*symbol] == length)).collect();
        Code { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits<'_>) -> usize {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for length in 1..16 {
            code |= bits.take(1);
            let count = self.counts[length];
            if code < first + count {
                return self.symbols[index + code - first];
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        panic!("no code")
    }
}

const LENGTH_BASE: [usize; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LENGTH_EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DISTANCE_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// The order a dynamic block lists its code length code's lengths in.
const LENGTH_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// The data a deflate stream holds.
pub(super) fn inflate(bytes: &[u8]) -> Vec<u8> {
    let (mut bits, mut out) = (Bits { bytes, at: 0 }, Vec::new());
    loop {
        let last = bits.take(1) == 1;
        match bits.take(2) {
            0 => {
                bits.at = bits.at.div_ceil(8) * 8;
                let start = bits.at / 8;
                let length = usize::from(u16::from_le_bytes([bytes[start], bytes[start + 1]]));
                out.extend_from_slice(&bytes[start + 4..start + 4 + length]);
                bits.at = (start + 4 + length) * 8;
            }
            1 => {
                let lengths: Vec<usize> = (0..288).map(|symbol| match symbol { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect();
                block(&mut bits, &mut out, &Code::of(&lengths), &Code::of(&[5; 30]));
            }
            2 => {
                let (literals, distances, code_lengths) = (bits.take(5) + 257, bits.take(5) + 1, bits.take(4) + 4);
                let mut order = [0; 19];
                for slot in LENGTH_ORDER.iter().take(code_lengths) {
                    order[*slot] = bits.take(3);
                }
                let lengths_code = Code::of(&order);
                let mut lengths = Vec::new();
                while lengths.len() < literals + distances {
                    match lengths_code.decode(&mut bits) {
                        16 => lengths.extend(vec![*lengths.last().expect("a length to repeat"); 3 + bits.take(2)]),
                        17 => lengths.extend(vec![0; 3 + bits.take(3)]),
                        18 => lengths.extend(vec![0; 11 + bits.take(7)]),
                        length => lengths.push(length),
                    }
                }
                block(&mut bits, &mut out, &Code::of(&lengths[..literals]), &Code::of(&lengths[literals..]));
            }
            kind => panic!("block kind {kind}"),
        }
        if last {
            return out;
        }
    }
}

/// One compressed block into `out`.
fn block(bits: &mut Bits<'_>, out: &mut Vec<u8>, literals: &Code, distances: &Code) {
    loop {
        match literals.decode(bits) {
            symbol @ 0..=255 => out.push(symbol as u8),
            256 => return,
            symbol => {
                let index = symbol - 257;
                let length = LENGTH_BASE[index] + bits.take(LENGTH_EXTRA[index]);
                let code = distances.decode(bits);
                let distance = DISTANCE_BASE[code] + bits.take(DISTANCE_EXTRA[code]);
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
        }
    }
}

#[test]
fn the_inflate_reads_a_stored_block_and_a_fixed_one() {
    assert_eq!(inflate(&[0x01, 0x03, 0x00, 0xFC, 0xFF, b'a', b'b', b'c']), b"abc", "stored");
    // "abcabcabc" with fixed codes: literals, then a copy of what came before.
    assert_eq!(inflate(&[0x4B, 0x4C, 0x4A, 0x4E, 0x04, 0x23, 0x00]), b"abcabcabc", "fixed codes");
}
