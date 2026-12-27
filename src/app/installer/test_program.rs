//! The program the system run tests install: a whole 64-bit Windows program
//! that returns at once and carries no version, followed by filler that no two
//! nearby pieces share, so it is copied in several pieces and a misplaced one
//! shows. The test program itself is some thirty times as long, and most of a
//! run went to hashing and copying it. No test starts it.

/// Long enough for several pieces of the copy, the last one short.
const LENGTH: usize = 2_500_000;
/// The step the file's parts are aligned to, and the memory's.
const FILE_STEP: u32 = 0x200;
const MEMORY_STEP: u32 = 0x1000;
const PE_OFFSET: u32 = 0x40;

/// The bytes every payload of those tests starts with.
pub(super) fn test_program() -> Vec<u8> {
    let mut bytes = vec![0; PE_OFFSET as usize];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3C..0x40].copy_from_slice(&PE_OFFSET.to_le_bytes());
    // x64, one section, no symbols, 240 bytes of optional header, a program
    // that takes any address.
    bytes.extend(b"PE\0\0");
    words(&mut bytes, &[0x8664, 1, 0, 0, 0, 0, 0, 0, 240, 0x22]);
    // PE32+, the linker's version, then the code's size, no data, where it
    // starts and where the code is.
    words(&mut bytes, &[0x20B, 14]);
    longs(&mut bytes, &[FILE_STEP, 0, 0, MEMORY_STEP, MEMORY_STEP]);
    bytes.extend(0x1_4000_0000_u64.to_le_bytes());
    longs(&mut bytes, &[MEMORY_STEP, FILE_STEP]);
    // Windows 6.0, no version of its own, the graphical subsystem.
    words(&mut bytes, &[6, 0, 0, 0, 6, 0, 0, 0]);
    longs(&mut bytes, &[MEMORY_STEP * 2, FILE_STEP, 0]);
    words(&mut bytes, &[2, 0x8160]);
    for size in [0x10_0000_u64, 0x1000, 0x10_0000, 0x1000] {
        bytes.extend(size.to_le_bytes());
    }
    // Sixteen directories, none used.
    longs(&mut bytes, &[0, 16]);
    bytes.resize(bytes.len() + 16 * 8, 0);
    bytes.extend(b".text\0\0\0");
    longs(&mut bytes, &[3, MEMORY_STEP, FILE_STEP, FILE_STEP, 0, 0, 0, 0x6000_0020]);
    bytes.resize(FILE_STEP as usize, 0);
    // xor eax, eax; ret
    bytes.extend([0x31, 0xC0, 0xC3]);
    bytes.resize(2 * FILE_STEP as usize, 0);
    bytes.extend((bytes.len()..LENGTH).map(|index| (index % 251) as u8));
    bytes
}

fn words(bytes: &mut Vec<u8>, values: &[u16]) {
    values.iter().for_each(|value| bytes.extend(value.to_le_bytes()));
}

fn longs(bytes: &mut Vec<u8>, values: &[u32]) {
    values.iter().for_each(|value| bytes.extend(value.to_le_bytes()));
}
