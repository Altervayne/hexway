//! The programs this Setup carries: the release `hexway.exe` and each
//! module's own program, and the licence files, built into the setup's own data
//! with their SHA-256 and their version, as the build wrote them. Before the
//! first page every one is hashed again: one damaged file is a damaged download,
//! which shows as damaged and installs nothing. That checks each file is whole;
//! it proves nothing about who made it.

// -- Crate Imports --
use crate::config::{HEXWAY_PROGRAM, MODULE_PROGRAMS, ModuleProgram};
use crate::sha256::sha256_hex;

/// One file the setup carries: a program, or a licence file.
pub(super) struct PayloadProgram {
    pub(super) name: &'static str,
    pub(super) bytes: &'static [u8],
    pub(super) sha256: &'static str,
    pub(super) version: &'static str,
}

// The build writes `PAYLOAD`, empty when it was asked for none, `LICENCES`,
// and `DOWNLOAD_PAGE`, the page a damaged download points to when the release
// names one.
include!(concat!(env!("OUT_DIR"), "/payload.rs"));

/// The program Hexway, when the setup carries it and every other file whole.
pub(super) fn checked_payload() -> Option<&'static PayloadProgram> {
    checked(PAYLOAD).filter(|_| LICENCES.iter().all(is_whole))
}

fn checked(payload: &'static [PayloadProgram]) -> Option<&'static PayloadProgram> {
    if !payload.iter().all(is_whole) {
        return None;
    }
    payload.iter().find(|program| program.name == HEXWAY_PROGRAM)
}

/// The licence files, which every run places beside the programs.
pub(super) fn licence_files() -> &'static [PayloadProgram] {
    LICENCES
}

/// A module this setup carries: with its own program, or with none when it is
/// part of Hexway's.
pub(super) type CarriedModule = (&'static ModuleProgram, Option<&'static PayloadProgram>);

/// Each module this setup carries.
pub(super) fn carried_modules() -> Vec<CarriedModule> {
    modules_in(PAYLOAD)
}

pub(super) fn modules_in(payload: &'static [PayloadProgram]) -> Vec<CarriedModule> {
    let carried = |file: &str| payload.iter().find(|program| program.name == file);
    let of = |module: &'static ModuleProgram| match module.file {
        Some(file) => carried(file).map(|program| (module, Some(program))),
        // Part of Hexway's program, so carried with it.
        None => carried(HEXWAY_PROGRAM).map(|_| (module, None)),
    };
    MODULE_PROGRAMS.iter().filter_map(of).collect()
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
    use super::{PayloadProgram, checked, is_whole, licence_files, modules_in};
    use crate::config::{HEXWAY_PROGRAM, LICENCE_FILES, MODULE_PROGRAMS};

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn a_damaged_module_program_is_a_damaged_download_and_each_carried_module_is_found() {
        let hexway = PayloadProgram { name: "hexway.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let hexpick = PayloadProgram { name: "hexpick.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let whole: &'static [PayloadProgram] = Box::leak(Box::new([hexway, hexpick]));
        assert_eq!(checked(whole).map(|program| program.name), Some("hexway.exe"));
        let named = |payload| -> Vec<_> {
            modules_in(payload).iter().map(|(module, program)| (module.token, program.map(|program| program.name))).collect()
        };
        assert_eq!(named(whole), [("hexpick", Some("hexpick.exe")), ("hexboard", None)]);
        let damaged = PayloadProgram { name: "hexpick.exe", bytes: b"abd", sha256: ABC, version: "1.1.0" };
        let hexway = PayloadProgram { name: "hexway.exe", bytes: b"abc", sha256: ABC, version: "1.1.0" };
        let one_damaged: &'static [PayloadProgram] = Box::leak(Box::new([hexway, damaged]));
        assert!(checked(one_damaged).is_none(), "Hexway's own is whole, the download is not");
        let alone: &'static [PayloadProgram] = &one_damaged[..1];
        assert!(checked(alone).is_some());
        assert_eq!(named(alone), [("hexboard", None)], "part of Hexway's own program");
        assert!(named(&[]).is_empty(), "a setup that carries nothing carries no module");
    }

    #[test]
    fn the_build_carries_hexway_and_every_module_s_program() {
        // `build/payload.rs` only runs with the payload folder set, so its
        // list is read as text: a program missing from it ships in no Setup.
        let source = include_str!("../../../build/payload.rs");
        let start = source.find("const PROGRAMS").expect("the build's program list");
        let list = &source[start..start + source[start..].find("];").expect("its end")];
        for name in std::iter::once(HEXWAY_PROGRAM).chain(MODULE_PROGRAMS.iter().filter_map(|module| module.file)) {
            assert!(list.contains(&format!("{name:?}")), "{name} is missing from build/payload.rs PROGRAMS");
        }
    }

    #[test]
    fn every_build_carries_the_licence_files_whole_as_they_are_in_the_source() {
        let carried = licence_files();
        assert!(carried.iter().map(|file| file.name).eq(LICENCE_FILES), "each once, in order");
        for file in carried {
            assert!(is_whole(file), "{}", file.name);
            let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file.name);
            assert!(std::fs::read(source).expect("at the root of the source") == file.bytes, "{}", file.name);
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
