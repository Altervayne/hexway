// ###############
// # Build steps #
// ###############
//
// Before the programs link: the resources each one carries, written as a
// `.res` file `link.exe` takes as one more input (a version resource that
// says what it is, the manifest, and its icons from `assets/`), and the
// payload `hexway-setup.exe` carries, the licence files among it. Std only: no resource compiler, no
// crate.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
#[path = "build/icon_group.rs"]
mod icon_group;
#[path = "src/platform/icon_ids.rs"]
mod icon_ids;
#[path = "src/config/install_record/licence_files.rs"]
mod licence_files;
#[path = "build/manifest.rs"]
mod manifest;
#[path = "build/payload.rs"]
mod payload;
#[path = "build/resource_file.rs"]
mod resource_file;
#[path = "src/sha256.rs"]
mod sha256;
#[path = "build/version_info.rs"]
mod version_info;

use icon_group::icon_resources;
use icon_ids::{HEXSNAP_ICON, PROGRAM_ICON};
use manifest::{MANIFEST, MANIFEST_ID};
use payload::{DOWNLOAD_PAGE_VARIABLE, PAYLOAD_VARIABLE, payload_source};
use resource_file::{RT_ICON, RT_MANIFEST, RT_VERSION, Resource, resource_file};
use version_info::{VersionWords, version_numbers, version_resource};

/// A program's icon groups, each with its id, its own one first.
type Icons = &'static [(u16, &'static str)];

/// Hexway's icon, then Hexsnap's for the Hexsnap editor it runs.
const HEXWAY_ICONS: Icons = &[(PROGRAM_ICON, "assets/hexway.ico"), (HEXSNAP_ICON, "assets/hexsnap.ico")];

/// Setup's icon: Hexway's alone.
const SETUP_ICONS: Icons = &[(PROGRAM_ICON, "assets/hexway.ico")];

/// Each module's own icon.
const HEXPICK_ICONS: Icons = &[(PROGRAM_ICON, "assets/hexpick.ico")];
const HEXSNAP_ICONS: Icons = &[(PROGRAM_ICON, "assets/hexsnap.ico")];
const HEXSPAN_ICONS: Icons = &[(PROGRAM_ICON, "assets/hexspan.ico")];

/// Each program: its name as Cargo knows it, its file, how its Properties
/// describe it, and its icon groups.
const PROGRAMS: [(&str, &str, &str, Icons); 5] = [
    ("hexway", "hexway.exe", "Hexway", HEXWAY_ICONS),
    ("hexway-setup", "hexway-setup.exe", "Hexway Setup", SETUP_ICONS),
    ("hexpick", "hexpick.exe", "Hexpick", HEXPICK_ICONS),
    ("hexsnap", "hexsnap.exe", "Hexsnap", HEXSNAP_ICONS),
    ("hexspan", "hexspan.exe", "Hexspan", HEXSPAN_ICONS),
];

/// The main thread's stack, in bytes. The linker's own 1 MB is too little for a
/// Hexway built with debug assertions, which overflowed it at its start.
const MAIN_STACK_BYTES: usize = 8 * 1024 * 1024;

/// The version resource's own id.
const VERSION_ID: u16 = 1;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build");
    println!("cargo:rerun-if-changed=src/platform/icon_ids.rs");
    println!("cargo:rerun-if-changed=src/config/install_record/licence_files.rs");
    for (_, icon_file) in HEXWAY_ICONS.iter().chain(HEXPICK_ICONS).chain(HEXSNAP_ICONS).chain(HEXSPAN_ICONS) {
        println!("cargo:rerun-if-changed={icon_file}");
    }
    println!("cargo:rerun-if-env-changed={PAYLOAD_VARIABLE}");
    println!("cargo:rerun-if-env-changed={DOWNLOAD_PAGE_VARIABLE}");
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo sets the package version");
    println!("cargo:rustc-link-arg-bins=/STACK:{MAIN_STACK_BYTES}");
    for (bin, file_name, description, icon_files) in PROGRAMS {
        let words = VersionWords {
            numbers: version_numbers(&version),
            description,
            internal_name: bin,
            file_name,
        };
        let mut resources = vec![
            Resource { kind: RT_VERSION, id: VERSION_ID, data: version_resource(&words) },
            Resource { kind: RT_MANIFEST, id: MANIFEST_ID, data: MANIFEST.as_bytes().to_vec() },
        ];
        resources.extend(icons(icon_files));
        let res = out_dir.join(format!("{bin}.res"));
        write(&res, &resource_file(&resources));
        // `link.exe` takes a `.res` among its inputs and links it in.
        println!("cargo:rustc-link-arg-bin={bin}={}", res.display());
    }
    let folder = std::env::var_os(PAYLOAD_VARIABLE).filter(|folder| !folder.is_empty()).map(PathBuf::from);
    let page = std::env::var(DOWNLOAD_PAGE_VARIABLE).ok();
    let source = payload_source(folder.as_deref(), &out_dir, &version, page.as_deref());
    write(&out_dir.join("payload.rs"), source.as_bytes());
}

/// The resources of `icon_files`, each its own group under its id, its
/// images numbered on from the group before it; or stop the build saying
/// why.
fn icons(icon_files: Icons) -> Vec<Resource> {
    let mut resources: Vec<Resource> = Vec::new();
    for &(group_id, icon_file) in icon_files {
        let bytes = std::fs::read(icon_file).unwrap_or_else(|error| panic!("{icon_file} cannot be read: {error}"));
        let first_image_id = resources.iter().filter(|resource| resource.kind == RT_ICON).count() as u16 + 1;
        let group = icon_resources(&bytes, group_id, first_image_id).unwrap_or_else(|reason| panic!("{icon_file}: {reason}"));
        resources.extend(group);
    }
    resources
}

/// Write `bytes` to `path`, or stop the build saying why.
fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|error| panic!("{} cannot be written: {error}", path.display()));
}
