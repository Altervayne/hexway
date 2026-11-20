//! What checking icons against their sources asks of Windows: background
//! processing mode for the thread that checks, so its CPU, disk and memory
//! work yields to what the person is doing, and the full names of the
//! packages installed for the current user under one package family. A
//! full name carries the package's version, so a package updated in place
//! reads differently. The names are read out of the text buffer the call
//! fills, never through the pointers it writes beside them.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
use windows::core::{HSTRING, PWSTR};

/// How many times the names are asked for when a package is installed
/// between the size query and the read.
const TRIES: usize = 3;

/// Put the calling thread in background processing mode until it ends.
/// Returns false when Windows refuses, as it does for a thread already in
/// it; the thread then runs at its own priority.
pub fn enter_background_mode() -> bool {
    // SAFETY: the current thread's pseudo handle, which needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }.is_ok()
}

/// The full names of the packages installed for `family`, in no set order;
/// none when the family has no package. `None` when they cannot be read.
pub fn package_full_names(family: &str) -> Option<Vec<String>> {
    let family = HSTRING::from(family);
    for _ in 0..TRIES {
        let (mut count, mut length) = (0u32, 0u32);
        // SAFETY: a size query: no array and no buffer are passed, and both
        // counts are locals the call writes.
        let sized = unsafe { GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None) };
        if sized == ERROR_SUCCESS && count == 0 {
            return Some(Vec::new());
        }
        if sized != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut buffer = vec![0u16; length as usize];
        // SAFETY: `names` holds `count` pointers and `buffer` holds `length`
        // units, as the call is told; it writes within both.
        let read = unsafe {
            GetPackagesByPackageFamily(&family, &mut count, Some(names.as_mut_ptr()), &mut length, Some(PWSTR(buffer.as_mut_ptr())))
        };
        if read == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if read != ERROR_SUCCESS {
            return None;
        }
        let written = buffer.get(..length as usize).unwrap_or(&buffer);
        let names = written
            .split(|unit| *unit == 0)
            .filter(|name| !name.is_empty())
            .take(count as usize)
            .map(String::from_utf16_lossy)
            .collect();
        return Some(names);
    }
    None
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::package_full_names;

    #[test]
    #[ignore = "reads the packages this machine has installed"]
    fn an_installed_family_names_its_versions_and_another_has_none() {
        let names = package_full_names("Microsoft.WindowsCalculator_8wekyb3d8bbwe").expect("the names read");
        assert!(!names.is_empty(), "Calculator ships with Windows");
        assert!(names.iter().all(|name| name.starts_with("Microsoft.WindowsCalculator_")), "{names:?}");
        assert_eq!(package_full_names("Contoso.NeverInstalled_8wekyb3d8bbwe"), Some(Vec::new()));
    }
}
