//! The free space where a folder goes: asked of the nearest folder on its
//! path that exists, so a folder not yet created reports its drive. The
//! space counted is what this account may use, quotas included.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// The bytes free to this account on the volume `path` would be on.
pub fn free_space(path: &Path) -> Option<u64> {
    let existing = path.ancestors().find(|ancestor| ancestor.is_dir())?;
    let name = HSTRING::from(existing.as_os_str());
    let mut free = 0u64;
    // SAFETY: a null-terminated folder path; one count written into `free`.
    unsafe { GetDiskFreeSpaceExW(&name, Some(&mut free), None, None) }.ok()?;
    Some(free)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::free_space;

    #[test]
    fn a_folder_not_yet_made_reports_its_drive() {
        let temp = std::env::temp_dir();
        let made = free_space(&temp).expect("the temp folder's drive");
        let missing = temp.join("hexway-free-space-missing").join("deeper");
        assert!(free_space(&missing).is_some_and(|free| free > 0));
        assert!(made > 0);
    }
}
