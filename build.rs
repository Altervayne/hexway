// ###############
// # Build steps #
// ###############
//
// Before the programs link: the resources each one carries, written as a
// `.res` file `link.exe` takes as one more input (a version resource that
// says what it is, the manifest, and the icon from `assets/hexway.ico`), and
// the payload `hexway-setup.exe` carries. Std only: no resource compiler, no
// crate.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
#[path = "build/icon_group.rs"]
mod icon_group;
#[path = "build/manifest.rs"]
mod manifest;
#[path = "build/payload.rs"]
mod payload;
#[path = "build/resource_file.rs"]
mod resource_file;
#[path = "src/config/trust/sha256.rs"]
mod sha256;
#[path = "build/version_info.rs"]
mod version_info;

use icon_group::icon_resources;
use manifest::{MANIFEST, MANIFEST_ID};
use payload::{DOWNLOAD_PAGE_VARIABLE, PAYLOAD_VARIABLE, payload_source};
use resource_file::{RT_MANIFEST, RT_VERSION, Resource, resource_file};
use version_info::{VersionWords, version_numbers, version_resource};

/// The icon both programs carry.
const ICON_FILE: &str = "assets/hexway.ico";

/// Each program: its name as Cargo knows it, its file, and how its
/// Properties describe it.
const PROGRAMS: [(&str, &str, &str); 2] = [
    ("hexway", "hexway.exe", "Hexway"),
    ("hexway-setup", "hexway-setup.exe", "Hexway Setup"),
];

/// The version resource's own id.
const VERSION_ID: u16 = 1;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build");
    println!("cargo:rerun-if-changed={ICON_FILE}");
    println!("cargo:rerun-if-env-changed={PAYLOAD_VARIABLE}");
    println!("cargo:rerun-if-env-changed={DOWNLOAD_PAGE_VARIABLE}");
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo sets the package version");
    let icon = std::fs::read(ICON_FILE).unwrap_or_else(|error| panic!("{ICON_FILE} cannot be read: {error}"));
    let icon = icon_resources(&icon).unwrap_or_else(|reason| panic!("{ICON_FILE}: {reason}"));
    for (bin, file_name, description) in PROGRAMS {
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
        resources.extend(icon.iter().map(|resource| Resource {
            kind: resource.kind,
            id: resource.id,
            data: resource.data.clone(),
        }));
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

/// Write `bytes` to `path`, or stop the build saying why.
fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|error| panic!("{} cannot be written: {error}", path.display()));
}
