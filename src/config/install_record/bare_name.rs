//! The one check every name in `install.ini` passes before anything acts on
//! it: a bare file name inside its folder. No separator, no drive or stream
//! colon, no `.` or `..`, no name Windows would trim or read as a device, and
//! no comma, which separates the names of a list, so a hand-edited record can
//! never point a removal anywhere else.

/// Characters Windows refuses in a file name, the separators and the colon
/// among them, and the comma that separates a list's names.
const REFUSED_CHARACTERS: [char; 10] = ['\\', '/', ':', '<', '>', '"', '|', '?', '*', ','];

/// Names Windows reads as devices, with or without an extension.
const DEVICE_NAMES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

/// The ports Windows reads as devices, followed by one digit, 0 to 9, or a
/// superscript one, two or three.
const PORT_NAMES: [&str; 2] = ["com", "lpt"];
const PORT_SUPERSCRIPTS: [char; 3] = ['\u{b9}', '\u{b2}', '\u{b3}'];

/// Whether `name` is a bare file name that stays in its folder.
pub fn is_bare_file_name(name: &str) -> bool {
    let refused = |character: char| character.is_control() || REFUSED_CHARACTERS.contains(&character);
    if name.is_empty() || name.chars().any(refused) {
        return false;
    }
    // Windows trims a trailing dot or space, so `...` would name the folder.
    if name.ends_with('.') || name.ends_with(' ') || name.starts_with(' ') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    !is_device_name(stem)
}

/// Whether `stem`, a name without its extension, names a device.
fn is_device_name(stem: &str) -> bool {
    if DEVICE_NAMES.iter().any(|device| stem.eq_ignore_ascii_case(device)) {
        return true;
    }
    let mut characters = stem.chars();
    let port: String = characters.by_ref().take(3).collect();
    let number: Vec<char> = characters.collect();
    PORT_NAMES.iter().any(|name| port.eq_ignore_ascii_case(name))
        && matches!(number.as_slice(), [digit] if digit.is_ascii_digit() || PORT_SUPERSCRIPTS.contains(digit))
}

/// Whether `name` is a bare shortcut name: a bare file name ending in `.lnk`.
pub fn is_bare_shortcut_name(name: &str) -> bool {
    is_bare_file_name(name)
        && name.len() > 4
        && name.get(name.len() - 4..).is_some_and(|extension| extension.eq_ignore_ascii_case(".lnk"))
}
