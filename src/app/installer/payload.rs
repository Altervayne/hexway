//! The program this Setup carries: the release `hexway.exe`, built into the
//! setup's own data with its SHA-256 and its version, as the build wrote
//! them. Before the first page the bytes are hashed again: a damaged
//! download shows as damaged and installs nothing. That checks the file is
//! whole; it proves nothing about who made it.

// -- Crate Imports --
use crate::config::sha256_hex;

/// One program the setup carries.
pub(super) struct PayloadProgram {
    pub(super) name: &'static str,
    pub(super) bytes: &'static [u8],
    pub(super) sha256: &'static str,
    pub(super) version: &'static str,
}

// The build writes `PAYLOAD`, empty when it was asked for none, and
// `DOWNLOAD_PAGE`, the page a damaged download points to when the release
// names one.
include!(concat!(env!("OUT_DIR"), "/payload.rs"));

/// The program Hexway, when the setup carries it whole.
pub(super) fn checked_payload() -> Option<&'static PayloadProgram> {
    PAYLOAD.iter().find(|program| program.name == crate::config::HEXWAY_PROGRAM && is_whole(program))
}

/// Whether `program`'s bytes still hash to what the build wrote.
fn is_whole(program: &PayloadProgram) -> bool {
    !program.bytes.is_empty() && sha256_hex(program.bytes) == program.sha256
}

/// The page to download Hexway again from, when the release names one.
pub(super) fn download_page() -> Option<&'static str> {
    DOWNLOAD_PAGE
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PayloadProgram, is_whole};

    #[test]
    fn a_program_is_whole_only_when_its_bytes_hash_to_the_build_s_hash() {
        let program = PayloadProgram {
            name: "hexway.exe",
            bytes: b"abc",
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            version: "1.0.0",
        };
        assert!(is_whole(&program));
        assert!(!is_whole(&PayloadProgram { bytes: b"abd", ..program }), "one byte changed");
        assert!(!is_whole(&PayloadProgram { bytes: b"", sha256: "", ..program }), "nothing carried");
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(!is_whole(&PayloadProgram { bytes: b"", sha256: empty, ..program }), "empty, even when it hashes right");
    }
}
