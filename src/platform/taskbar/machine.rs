//! What binds the takeover to this Windows installation and build: the
//! installation's `MachineGuid`, read from the registry and never written,
//! and Windows' build number as the system reports it, unaffected by the
//! compatibility answers an unmanifested program gets from `GetVersionExW`.

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::core::{s, w};

/// The room for the `MachineGuid` text, in characters.
const GUID_ROOM: usize = 64;

/// This Windows installation's `MachineGuid`, read only, or `None` when it
/// cannot be read.
pub fn machine_guid() -> Option<String> {
    let mut buffer = [0u16; GUID_ROOM];
    let mut size = (GUID_ROOM * 2) as u32;
    // SAFETY: a static key path and value name; the buffer holds `size`
    // bytes, which the call writes at most.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Cryptography"),
            w!("MachineGuid"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(GUID_ROOM);
    let text = String::from_utf16_lossy(&buffer[..length]);
    (!text.trim().is_empty()).then_some(text)
}

/// Windows' build number, such as 26200, or `None` when it cannot be read.
pub fn windows_build() -> Option<u32> {
    // SAFETY: ntdll is in every process; the name is static.
    let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }.ok()?;
    // SAFETY: looks up an export of a loaded module by a static name.
    let address = unsafe { GetProcAddress(ntdll, s!("RtlGetVersion")) }?;
    // SAFETY: `RtlGetVersion` takes one pointer to an OSVERSIONINFOW and
    // returns an NTSTATUS.
    let get_version: unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32 = unsafe { std::mem::transmute(address) };
    let mut version = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    // SAFETY: a correctly sized structure the call fills.
    let status = unsafe { get_version(&mut version) };
    (status >= 0 && version.dwBuildNumber != 0).then_some(version.dwBuildNumber)
}
