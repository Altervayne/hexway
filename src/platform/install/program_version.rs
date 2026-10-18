//! What a program on disk says its version is: the file version in its
//! version resource, as Explorer's Properties show it. Setup reads the
//! installed `hexway.exe` this way; the resource wins over the install
//! record when the two disagree.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::core::{HSTRING, w};

/// The fixed part's signature.
const FIXED_SIGNATURE: u32 = 0xFEEF_04BD;

/// The file version of the program at `path`: major, minor, patch, build.
/// `None` for a missing file or one with no version resource.
pub fn program_version(path: &Path) -> Option<[u16; 4]> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: a null-terminated path; no handle is asked for.
    let size = unsafe { GetFileVersionInfoSizeW(&name, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: the buffer holds exactly `size` bytes.
    unsafe { GetFileVersionInfoW(&name, None, size, block.as_mut_ptr().cast()) }.ok()?;
    let mut fixed: *mut core::ffi::c_void = core::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: the root query points into `block`, which outlives the read
    // below; the length says how many bytes it holds.
    let found = unsafe { VerQueryValueW(block.as_ptr().cast(), w!("\\"), &mut fixed, &mut length) };
    if !found.as_bool() || fixed.is_null() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    // SAFETY: the query found a fixed part of at least its size inside
    // `block`; it is copied out unaligned.
    let information = unsafe { core::ptr::read_unaligned(fixed as *const VS_FIXEDFILEINFO) };
    if information.dwSignature != FIXED_SIGNATURE {
        return None;
    }
    let (high, low) = (information.dwFileVersionMS, information.dwFileVersionLS);
    Some([(high >> 16) as u16, high as u16, (low >> 16) as u16, low as u16])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::program_version;

    #[test]
    fn a_missing_program_or_one_without_a_version_has_none() {
        let missing = std::env::temp_dir().join(format!("hexway-version-missing-{}.exe", std::process::id()));
        assert_eq!(program_version(&missing), None);
        let text = std::env::temp_dir().join(format!("hexway-version-text-{}.txt", std::process::id()));
        std::fs::write(&text, b"not a program").expect("scratch");
        assert_eq!(program_version(&text), None);
        let _ = std::fs::remove_file(&text);
    }

    #[test]
    fn a_system_program_says_its_version() {
        let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").expect("Windows' folder"))
            .join(r"System32\notepad.exe");
        // A program with no manifest is told an older Windows major version,
        // so only the build is checked.
        let version = program_version(&notepad).expect("Notepad carries a version");
        assert!(version[2] > 0, "{version:?}");
    }
}
