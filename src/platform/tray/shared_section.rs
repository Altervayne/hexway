//! Reading a section shell32 placed in Hexway's own process for a taskbar
//! list call (an overlay's description, a thumbnail toolbar's buttons or
//! images): mapped read-only inside the call, read no further than the
//! committed region the view starts, and unmapped before the call is
//! answered. Any process can send the tray window any value, so the value
//! is only ever handed to `MapViewOfFile`, which fails cleanly on anything
//! that is not a section handle of this process; it is never taken for a
//! pointer, and no other process is ever opened.

// -- Windows Imports --
use windows::Win32::Foundation::{GetLastError, HANDLE};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEM_COMMIT, MEMORY_BASIC_INFORMATION, MapViewOfFile, PAGE_GUARD, PAGE_NOACCESS, UnmapViewOfFile,
    VirtualQuery,
};

/// The most bytes of a section read.
const MOST_SECTION_BYTES: usize = 1024 * 1024;

/// Why a section could not be read, for the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SectionFailure {
    /// The value was zero, so no section was named.
    Empty,
    /// Mapping the section failed with this win32 error.
    Map(u32),
    /// The view mapped, but starts no readable committed region.
    Region,
}

/// `read` the region of the section `value` names, mapped for the call;
/// `None` when it names no section, or the view starts no readable region.
pub(super) fn read_section<T>(value: isize, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    read_section_checked(value, read).ok()
}

/// As `read_section`, with the step that failed when nothing could be read.
pub(super) fn read_section_checked<T>(value: isize, read: impl FnOnce(&[u8]) -> T) -> Result<T, SectionFailure> {
    if value == 0 {
        return Err(SectionFailure::Empty);
    }
    // SAFETY: asks the system to map the section the value names, read-only;
    // a value that names no section of this process fails with null, and
    // the value itself is never read through.
    let view = unsafe { MapViewOfFile(HANDLE(value as *mut core::ffi::c_void), FILE_MAP_READ, 0, 0, 0) };
    if view.Value.is_null() {
        // SAFETY: reads this thread's last error, set by the call above.
        return Err(SectionFailure::Map(unsafe { GetLastError() }.0));
    }
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: describes the region the view starts into a struct of its size.
    let described = unsafe { VirtualQuery(Some(view.Value), &mut region, size_of::<MEMORY_BASIC_INFORMATION>()) };
    let readable = described != 0
        && region.State == MEM_COMMIT
        && region.Protect.0 & (PAGE_GUARD.0 | PAGE_NOACCESS.0) == 0
        && region.Protect.0 != 0;
    let length = if readable { (region.BaseAddress as usize + region.RegionSize).saturating_sub(view.Value as usize) } else { 0 };
    let read = (length > 0)
        .then(|| {
            // SAFETY: `length` bytes from the view lie in one committed, readable
            // region the view maps; they are read before the view is unmapped.
            let bytes = unsafe { std::slice::from_raw_parts(view.Value as *const u8, length.min(MOST_SECTION_BYTES)) };
            read(bytes)
        })
        .ok_or(SectionFailure::Region);
    // SAFETY: the view mapped above, unmapped once.
    unsafe {
        let _ = UnmapViewOfFile(view);
    }
    read
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::read_section;
    use crate::tray::description_of;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile};

    /// A section of this test's own process holding `bytes`, closed on drop.
    struct Section(HANDLE);

    impl Section {
        fn holding(bytes: &[u8]) -> Section {
            // SAFETY: a page-file section of this process, written through a
            // view made and unmapped here.
            unsafe {
                let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 4096, None).expect("a section");
                let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, 0);
                assert!(!view.Value.is_null());
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), view.Value as *mut u8, bytes.len());
                let _ = UnmapViewOfFile(view);
                Section(handle)
            }
        }
    }

    impl Drop for Section {
        fn drop(&mut self) {
            // SAFETY: the handle made above, closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    #[test]
    fn a_section_s_description_reads_from_its_region_and_its_view_goes() {
        let mut bytes = vec![0u8; 16];
        bytes.extend("3 unread messages".encode_utf16().flat_map(u16::to_le_bytes));
        bytes.extend([0, 0]);
        let section = Section::holding(&bytes);
        let read = read_section(section.0.0 as isize, |region| {
            assert!(region.len() >= 4096, "the whole committed region");
            description_of(region)
        });
        let text = read.expect("mapped").expect("read").expect("words");
        assert_eq!(text.as_str(), "3 unread messages");
        let value = section.0.0 as isize;
        drop(section);
        assert!(read_section(value, |_| ()).is_none(), "a section closed since");
    }

    #[test]
    fn a_value_that_names_no_section_is_refused_without_a_fault() {
        let refused = |value: isize| read_section(value, |_| ()).is_none();
        // Values no open handle of a test process takes, the two pseudo
        // handles, and the atom-like value shell32's sections looked like.
        for junk in [0, 1, 0x1234_5678, 0x7FFF_FFFC, -1, -2, isize::MAX, isize::MIN, 0xC09D] {
            assert!(refused(junk), "{junk:#X}");
        }
        let file = std::fs::File::open(std::env::current_exe().expect("this test's program")).expect("opened");
        assert!(refused(file.as_raw_handle() as isize), "a file handle is no section");
    }
}
