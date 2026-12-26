//! Other apps' jump lists, read and run on a worker's single-threaded
//! apartment: Windows' recent and frequent items through
//! `IApplicationDocumentLists`, only while "Show recently opened items" is on
//! and no policy turns recent documents off (`recent`); the app's own
//! `.customDestinations-ms` file by the hash of its ID, framed by the pure
//! reader and each link loaded by the shell's own link object (`custom`);
//! an item's own icon, on the imagery worker (`icon`); and an item's default
//! verb through its context menu (`run`). No shell
//! object or handle leaves this module: an item is its title and the bytes
//! it is rebuilt from. Every text shown is capped and screened.

// Submodules.
mod custom;
mod icon;
mod recent;
mod run;

pub use custom::{CustomStamp, custom_stamp, read_custom};
pub(in crate::platform) use icon::jump_icon;
pub(in crate::platform) use recent::{id_list_bytes, shell_item};
pub use recent::{RecentKind, read_recent, remove_recent};
pub use run::{JumpRun, run_jump_item};

// -- Windows Imports --
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::core::HSTRING;

/// The longest text shown, in characters.
const LONGEST_TEXT: usize = 260;
/// The room for a resolved `@resource` string, in UTF-16 units.
const RESOURCE_ROOM: usize = 512;

/// `raw` as a menu shows it: an indirect `@` string resolved, each control
/// character a space, trimmed, and at most 260 characters; `None` when
/// nothing is left.
fn shown_text(raw: &str) -> Option<String> {
    let resolved = if raw.starts_with('@') { indirect_string(raw)? } else { raw.to_owned() };
    let printable: String = resolved
        .chars()
        .map(|character| if character.is_control() { ' ' } else { character })
        .take(LONGEST_TEXT)
        .collect();
    let trimmed = printable.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// The string an `@file,-id` reference names, through the shell's loader.
fn indirect_string(reference: &str) -> Option<String> {
    let mut buffer = [0u16; RESOURCE_ROOM];
    // SAFETY: a NUL-terminated reference that outlives the call, and a
    // buffer whose length the call is given.
    unsafe { SHLoadIndirectString(&HSTRING::from(reference), &mut buffer, None) }.ok()?;
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::shown_text;

    #[test]
    fn a_shown_text_is_one_capped_line() {
        assert_eq!(shown_text("  New\tInPrivate\r\nwindow "), Some("New InPrivate  window".to_owned()));
        assert_eq!(shown_text(&"x".repeat(400)).map(|text| text.chars().count()), Some(260));
        assert_eq!(shown_text(" \n "), None);
    }
}
