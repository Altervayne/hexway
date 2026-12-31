//! A keyboard layout's display name, as Windows' language settings write it,
//! from the machine's list of layouts. A handle's high word is the layout's
//! registry name, unless it starts with F: then it carries the layout's
//! `Layout Id`, which one entry of the list holds. An input method's handle is
//! its registry name whole. A name is read once a run: it changes only with
//! Windows' display language, at a sign-out.

// -- Std Imports --
use std::cell::RefCell;
use std::collections::HashMap;

// -- Windows Imports --
use windows::Win32::Globalization::LOCALE_SISO3166CTRYNAME;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::core::HSTRING;

// -- Crate Imports --
use super::{locale_name, locale_text};
use crate::platform::registry_read::{self, Hive};

const LAYOUTS: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
/// The room for a localized name, in characters.
const NAME_ROOM: usize = 256;

thread_local! {
    static NAMES: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    static COUNTRIES: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
}

/// Where a handle's layout is in the list.
#[derive(Debug, PartialEq, Eq)]
enum Entry {
    /// The entry of this name.
    Named(String),
    /// The entry whose `Layout Id` is this.
    WithId(u16),
}

fn entry_of(handle: usize) -> Entry {
    let high = (handle >> 16) as u16;
    match high & 0xF000 {
        0xF000 => Entry::WithId(high & 0x0FFF),
        0xE000 => Entry::Named(format!("{:08X}", handle as u32)),
        _ => {
            let klid = if high == 0 { handle as u16 } else { high };
            Entry::Named(format!("{klid:08X}"))
        }
    }
}

/// The name of the layout `handle` names; empty when the list has none.
pub(super) fn layout_name(handle: usize) -> String {
    if let Some(name) = NAMES.with(|names| names.borrow().get(&handle).cloned()) {
        return name;
    }
    let name = read_name(handle).unwrap_or_default();
    NAMES.with(|names| names.borrow_mut().insert(handle, name.clone()));
    name
}

/// The registry name of the layout `handle` names, eight hexadecimal digits
/// whose low half is the language the keyboard was made for.
fn entry_name(handle: usize) -> Option<String> {
    match entry_of(handle) {
        Entry::Named(entry) => Some(entry),
        Entry::WithId(id) => registry_read::subkeys(Hive::Machine, LAYOUTS).into_iter().find(|entry| {
            let held = registry_read::text(Hive::Machine, &format!(r"{LAYOUTS}\{entry}"), "Layout Id");
            held.and_then(|held| u16::from_str_radix(&held, 16).ok()) == Some(id)
        }),
    }
}

/// The language of the layout entry `name`.
fn entry_language(name: &str) -> Option<u16> {
    u32::from_str_radix(name, 16).ok().map(|bits| (bits & 0xFFFF) as u16)
}

/// The two-letter ISO country of the keyboard `handle` names, from its entry's
/// language, not the handle's own, which is the input language; empty when it
/// is not known.
pub(super) fn layout_country(handle: usize) -> String {
    if let Some(country) = COUNTRIES.with(|held| held.borrow().get(&handle).cloned()) {
        return country;
    }
    let language = entry_name(handle).and_then(|name| entry_language(&name));
    let country = language.and_then(|language| {
        locale_text(&locale_name(language)?, LOCALE_SISO3166CTRYNAME)
    });
    let country = country.unwrap_or_default().to_uppercase();
    COUNTRIES.with(|held| held.borrow_mut().insert(handle, country.clone()));
    country
}

fn read_name(handle: usize) -> Option<String> {
    let entry = entry_name(handle)?;
    let key = format!(r"{LAYOUTS}\{entry}");
    let localized = registry_read::text(Hive::Machine, &key, "Layout Display Name").and_then(|reference| indirect(&reference));
    localized.or_else(|| registry_read::text(Hive::Machine, &key, "Layout Text"))
}

/// The string a `@file,-id` reference names.
fn indirect(reference: &str) -> Option<String> {
    let mut buffer = [0u16; NAME_ROOM];
    // SAFETY: a NUL-terminated reference that outlives the call, and a buffer
    // of known length.
    unsafe { SHLoadIndirectString(&HSTRING::from(reference), &mut buffer, None) }.ok()?;
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(NAME_ROOM);
    (length > 0).then(|| String::from_utf16_lossy(&buffer[..length]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Entry, entry_language, entry_of};

    #[test]
    fn a_handle_names_its_entry_by_its_high_word_or_by_its_layout_id() {
        let named = |entry: &str| Entry::Named(entry.to_owned());
        assert_eq!(entry_of(0x040C_040C), named("0000040C"));
        assert_eq!(entry_of(0x0409_040C), named("00000409"), "a layout under another language");
        assert_eq!(entry_of(0xFFFF_FFFF_F001_0409), Entry::WithId(1), "as the handle is widened");
        assert_eq!(entry_of(0xF02B_040C), Entry::WithId(0x2B));
        assert_eq!(entry_of(0xFFFF_FFFF_E001_0411), named("E0010411"));
    }

    #[test]
    fn a_keyboard_s_own_language_is_its_entry_s_not_the_input_language_s() {
        // The French keyboard under English (US).
        let Entry::Named(entry) = entry_of(0x040C_0409) else {
            panic!("named");
        };
        assert_eq!(entry_language(&entry), Some(0x040C));
        assert_eq!(entry_language("00020409"), Some(0x0409), "US International");
        assert_eq!(entry_language("E0010411"), Some(0x0411));
        assert_eq!(entry_language("junk"), None);
    }
}
