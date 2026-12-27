//! What `hexway-setup.exe` carries. `HEXWAY_SETUP_PAYLOAD` names a folder
//! holding the programs, the release `hexway.exe`, `hexpick.exe`,
//! `hexsnap.exe` and `hexspan.exe`; the licence files come from the root of
//! the source, in every build. Each is copied into the build's own folder,
//! hashed there, and included from that copy, so the bytes hashed are the
//! bytes carried. A program's version resource must say this package's
//! version, so a stale one never ships under a new one. With the variable
//! unset the setup carries no program and says so when run, so a plain build,
//! the lints and the tests still cover its code.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::licence_files::LICENCE_FILES;
use super::sha256::sha256_hex;
use super::version_info::{file_version_of, version_numbers};

/// The variable naming the folder the programs come from.
pub const PAYLOAD_VARIABLE: &str = "HEXWAY_SETUP_PAYLOAD";

/// The variable holding the download page's address, when there is one.
pub const DOWNLOAD_PAGE_VARIABLE: &str = "HEXWAY_DOWNLOAD_PAGE";

/// The programs carried, by file name.
const PROGRAMS: [&str; 4] = ["hexway.exe", "hexpick.exe", "hexsnap.exe", "hexspan.exe"];

/// The source of the payload's module: the programs from `folder`, or none,
/// the licence files, and the download page's address.
pub fn payload_source(folder: Option<&Path>, out_dir: &Path, version: &str, download_page: Option<&str>) -> String {
    let mut entries = String::new();
    if let Some(folder) = folder {
        for name in PROGRAMS {
            entries.push_str(&program_entry(folder, out_dir, name, version));
        }
    }
    let licences: String =
        LICENCE_FILES.iter().map(|name| carried_entry(&read_source(Path::new(name)), out_dir, name, version)).collect();
    let page = match download_page.filter(|page| page.starts_with("https://")) {
        Some(page) => format!("Some({page:?})"),
        None => "None".to_owned(),
    };
    format!(
        "pub(super) const PAYLOAD: &[PayloadProgram] = &[{entries}];\n\
         pub(super) const LICENCES: &[PayloadProgram] = &[{licences}];\n\
         pub(super) const DOWNLOAD_PAGE: Option<&str> = {page};\n"
    )
}

/// One program's entry, copied from `folder` into `out_dir`.
fn program_entry(folder: &Path, out_dir: &Path, name: &str, version: &str) -> String {
    let source = folder.join(name);
    let bytes = read_source(&source);
    let found = file_version_of(&bytes);
    let wanted = version_numbers(version);
    if found != Some(wanted) {
        panic!("{} says version {found:?}, not {version}: build it again first", source.display());
    }
    carried_entry(&bytes, out_dir, name, version)
}

/// The bytes of `source`, which the build runs again for when it changes.
fn read_source(source: &Path) -> Vec<u8> {
    println!("cargo:rerun-if-changed={}", source.display());
    std::fs::read(source).unwrap_or_else(|error| panic!("{} cannot be read: {error}", source.display()))
}

/// The entry of the file `name` holding `bytes`, written into `out_dir`.
fn carried_entry(bytes: &[u8], out_dir: &Path, name: &str, version: &str) -> String {
    let copy = out_dir.join(name);
    std::fs::write(&copy, bytes).unwrap_or_else(|error| panic!("{} cannot be written: {error}", copy.display()));
    // Hash what was written, read back, so the hash and the included bytes
    // are one file.
    let written = std::fs::read(&copy).unwrap_or_else(|error| panic!("{} cannot be read: {error}", copy.display()));
    let hash = sha256_hex(&written);
    let path = copy.to_string_lossy().into_owned();
    format!(
        "PayloadProgram {{ name: {name:?}, bytes: include_bytes!({path:?}), sha256: {hash:?}, version: {version:?} }},"
    )
}
