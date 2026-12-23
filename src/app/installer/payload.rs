//! The programs this Setup carries: the release `hexway.exe` and each
//! module's program, built into the setup's own data with their SHA-256 and
//! their version, as the build wrote them. Before the first page every one
//! is hashed again: one damaged program is a damaged download, which shows
//! as damaged and installs nothing. That checks each file is whole; it
//! proves nothing about who made it.

// -- Crate Imports --
use crate::config::{MODULE_PROGRAMS, ModuleProgram};
use crate::sha256::sha256_hex;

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

/// The program Hexway, when the setup carries it and every other program
/// whole.
pub(super) fn checked_payload() -> Option<&'static PayloadProgram> {
    checked(PAYLOAD)
}

fn checked(payload: &'static [PayloadProgram]) -> Option<&'static PayloadProgram> {
    if !payload.iter().all(is_whole) {
        return None;
    }
    payload.iter().find(|program| program.name == crate::config::HEXWAY_PROGRAM)
}

/// Each module this setup carries, with its program.
pub(super) fn carried_modules() -> Vec<(&'static ModuleProgram, &'static PayloadProgram)> {
    modules_in(PAYLOAD)
}

fn modules_in(payload: &'static [PayloadProgram]) -> Vec<(&'static ModuleProgram, &'static PayloadProgram)> {
    MODULE_PROGRAMS
        .iter()
        .filter_map(|module| Some((module, payload.iter().find(|program| program.name == module.file)?)))
        .collect()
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
    use super::{PayloadProgram, checked, is_whole, modules_in};

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn a_damaged_module_program_is_a_damaged_download_and_each_carried_module_is_found() {
        let hexway = PayloadProgram { name: "hexway.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let hexpick = PayloadProgram { name: "hexpick.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let whole: &'static [PayloadProgram] = Box::leak(Box::new([hexway, hexpick]));
        assert_eq!(checked(whole).map(|program| program.name), Some("hexway.exe"));
        let modules: Vec<_> = modules_in(whole).iter().map(|(module, program)| (module.token, program.name)).collect();
        assert_eq!(modules, [("hexpick", "hexpick.exe")]);
        let damaged = PayloadProgram { name: "hexpick.exe", bytes: b"abd", sha256: ABC, version: "1.1.0" };
        let hexway = PayloadProgram { name: "hexway.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let one_damaged: &'static [PayloadProgram] = Box::leak(Box::new([hexway, damaged]));
        assert!(checked(one_damaged).is_none(), "Hexway's own is whole, the download is not");
        let alone: &'static [PayloadProgram] = &one_damaged[..1];
        assert!(checked(alone).is_some() && modules_in(alone).is_empty(), "a setup with no module carries none");
    }

    #[test]
    fn the_build_carries_hexway_and_every_module_s_program() {
        // `build/payload.rs` only runs with the payload folder set, so its
        // list is read as text: a program missing from it ships in no Setup.
        let source = include_str!("../../../build/payload.rs");
        let start = source.find("const PROGRAMS").expect("the build's program list");
        let list = &source[start..start + source[start..].find("];").expect("its end")];
        for name in std::iter::once(crate::config::HEXWAY_PROGRAM).chain(crate::config::MODULE_PROGRAMS.iter().map(|module| module.file)) {
            assert!(list.contains(&format!("{name:?}")), "{name} is missing from build/payload.rs PROGRAMS");
        }
    }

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
