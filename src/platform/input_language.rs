//! The input language of the window in front: its thread's keyboard layout,
//! whose low word names the language. A Store app's frame window runs on
//! another thread than the app itself, so its `CoreWindow` child's thread is
//! read instead. Its three-letter ISO name ("FRA") and the language's name in its
//! display language come from the locale data. Every call is a plain query
//! that never waits on another process.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SISO639LANGNAME2, LOCALE_SLOCALIZEDDISPLAYNAME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardLayoutList, HKL, MAPVK_VK_TO_VSC_EX, MapVirtualKeyExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
};
use windows::core::{PCWSTR, w};

/// The most keyboard layouts read.
const MOST_LAYOUTS: usize = 64;
/// A locale name's and a locale string's room, in characters.
const NAME_ROOM: usize = 85;
const TEXT_ROOM: usize = 128;

/// The input language as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputLanguage {
    /// Its three-letter ISO name, in capitals.
    pub letters: String,
    /// Its name in Windows' display language.
    pub name: String,
    /// Two or more input languages are installed.
    pub several: bool,
}

/// The language a layout's handle names: its low word.
fn language_of(layout_bits: usize) -> u16 {
    (layout_bits & 0xFFFF) as u16
}

/// How many different languages the layouts name.
fn distinct_languages(layouts: &[usize]) -> usize {
    let mut seen: Vec<u16> = Vec::new();
    for layout in layouts {
        let language = language_of(*layout);
        if !seen.contains(&language) {
            seen.push(language);
        }
    }
    seen.len()
}

/// The thread whose layout the person types into in `window`: the window's
/// own, or its `CoreWindow` child's for a Store app's frame.
fn input_thread(window: HWND) -> u32 {
    let mut class = [0u16; 64];
    // SAFETY: writes at most the buffer's length into it.
    let length = unsafe { GetClassNameW(window, &mut class) };
    let frame: Vec<u16> = "ApplicationFrameWindow".encode_utf16().collect();
    let target = if class.get(..length.max(0) as usize) == Some(frame.as_slice()) {
        // SAFETY: a lookup among the window's children by class.
        unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) }.unwrap_or(window)
    } else {
        window
    };
    // SAFETY: reads the window's thread; no process id is asked.
    unsafe { GetWindowThreadProcessId(target, None) }
}

/// A locale string of `locale` (NUL-terminated), when Windows has one.
fn locale_text(locale: &[u16], kind: u32) -> Option<String> {
    let mut text = [0u16; TEXT_ROOM];
    // SAFETY: a NUL-terminated locale name and a buffer of known length.
    let length = unsafe { GetLocaleInfoEx(PCWSTR(locale.as_ptr()), kind, Some(&mut text)) };
    let length = usize::try_from(length).ok().filter(|length| *length > 1)?;
    Some(String::from_utf16_lossy(&text[..length - 1]))
}

/// The scan code of `virtual_key` on the layout of the window in front, an
/// extended key's after an 0xE0 byte; 0 when no key of it makes one.
pub(super) fn foreground_scan_code(virtual_key: u32) -> u32 {
    // SAFETY: plain queries; with nothing in front the layout is this thread's.
    unsafe {
        let layout = GetKeyboardLayout(input_thread(GetForegroundWindow()));
        MapVirtualKeyExW(virtual_key, MAPVK_VK_TO_VSC_EX, Some(layout))
    }
}

/// The input language of the window in front, or `None` with nothing in
/// front or a language Windows cannot name.
pub fn foreground_input_language() -> Option<InputLanguage> {
    // SAFETY: reads the foreground window, which may be none.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    // SAFETY: reads the layout of a thread by its id; any id is accepted.
    let layout = unsafe { GetKeyboardLayout(input_thread(window)) };
    let mut locale = [0u16; NAME_ROOM];
    // SAFETY: writes at most the buffer's length.
    let length = unsafe { LCIDToLocaleName(u32::from(language_of(layout.0 as usize)), Some(&mut locale), 0) };
    if length <= 0 {
        return None;
    }
    let mut layouts = [HKL::default(); MOST_LAYOUTS];
    // SAFETY: fills at most the slice's length.
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
    let bits: Vec<usize> = layouts.iter().take(count.max(0) as usize).map(|layout| layout.0 as usize).collect();
    Some(InputLanguage {
        letters: locale_text(&locale, LOCALE_SISO639LANGNAME2)?.to_uppercase(),
        name: locale_text(&locale, LOCALE_SLOCALIZEDDISPLAYNAME)?,
        several: distinct_languages(&bits) > 1,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{distinct_languages, language_of};

    #[test]
    fn a_layout_names_its_language_in_its_low_word() {
        assert_eq!(language_of(0x040C_040C), 0x040C);
        assert_eq!(language_of(0xF020_0409), 0x0409);
    }

    #[test]
    fn two_layouts_of_one_language_are_one_language() {
        assert_eq!(distinct_languages(&[0x040C_040C, 0xF001_040C]), 1);
        assert_eq!(distinct_languages(&[0x040C_040C, 0x0409_0409]), 2);
        assert_eq!(distinct_languages(&[]), 0);
    }
}
