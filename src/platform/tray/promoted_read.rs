//! Windows' own list of tray icons, read and never written:
//! `HKCU\Control Panel\NotifyIconSettings`, one subkey per icon Windows has
//! seen. Four values are read from each, `ExecutablePath`, `UID`, `IconGuid`
//! and `IsPromoted`, and nothing else; a tooltip or a picture Windows keeps
//! there is never opened. The list is undocumented, so every surprise is
//! skipped: a missing key reads as nothing promoted, a value of another kind
//! or past 4 KB leaves its entry out, and at most 1,024 subkeys are read.

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::tray_facts::resolved_program;
use crate::config::parse_guid;
use crate::platform::consent::{OpenKey, subkey_name};
use crate::tray::PromotedEntry;

/// The most subkeys read, and the room for a text value in characters.
const MOST_ENTRIES: u32 = 1024;
const TEXT_ROOM: usize = 2048;

/// Every entry Windows' list holds that reads.
pub(super) fn read_promoted_icons() -> Vec<PromotedEntry> {
    let path: Vec<u16> = "Control Panel\\NotifyIconSettings\0".encode_utf16().collect();
    let Some(key) = OpenKey::open(HKEY_CURRENT_USER, &path) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for index in 0..MOST_ENTRIES {
        let Some(name) = subkey_name(&key, index) else {
            break;
        };
        let Some(program) = text_of(&key, &name, w!("ExecutablePath")).map(|program| resolved_program(&program)) else {
            continue;
        };
        let guid = text_of(&key, &name, w!("IconGuid")).and_then(|text| parse_guid(&text));
        entries.push(PromotedEntry {
            program,
            uid: number_of(&key, &name, w!("UID")),
            guid,
            promoted: number_of(&key, &name, w!("IsPromoted")) == Some(1),
        });
    }
    entries
}

/// The text value `value` of the subkey `subkey`, when it is text within
/// the room.
fn text_of(key: &OpenKey, subkey: &[u16], value: PCWSTR) -> Option<String> {
    let mut buffer = vec![0u16; TEXT_ROOM];
    let mut size = (TEXT_ROOM * 2) as u32;
    // SAFETY: `subkey` is NUL-terminated and `value` static; the buffer holds
    // `size` bytes, which the call writes at most.
    let read = unsafe {
        RegGetValueW(
            key.0,
            PCWSTR(subkey.as_ptr()),
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    let characters = (size as usize / 2).min(TEXT_ROOM);
    let text = String::from_utf16_lossy(&buffer[..characters]);
    let text = text.trim_end_matches('\0');
    (!text.is_empty()).then(|| text.to_owned())
}

/// The DWORD value `value` of the subkey `subkey`.
fn number_of(key: &OpenKey, subkey: &[u16], value: PCWSTR) -> Option<u32> {
    let mut number = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: as in `text_of`, into a u32 whose size is passed.
    let read = unsafe {
        RegGetValueW(
            key.0,
            PCWSTR(subkey.as_ptr()),
            value,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut number as *mut u32).cast()),
            Some(&mut size),
        )
    };
    (read == ERROR_SUCCESS).then_some(number)
}
