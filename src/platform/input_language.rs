//! The input language and keyboard layout of the window in front: its thread's
//! keyboard layout, whose low word names the language, and the switch to the
//! next installed one. A Store app's frame window runs on another thread than
//! the app itself, so its `CoreWindow` child's thread is read instead. A
//! console window names the thread of the program in it, which has no layout:
//! the window's own thread is the one of the input method window it owns. The
//! three-letter ISO name ("FRA") and the language's name in Windows' display
//! language come from the locale data. Every read is a plain query and the
//! switch is posted: nothing waits on another process.

// Submodules.
mod layout_names;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SISO639LANGNAME2, LOCALE_SLOCALIZEDDISPLAYNAME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardLayoutList, HKL, MAPVK_VK_TO_VSC_EX, MapVirtualKeyExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowThreadProcessId, PostMessageW,
    WM_INPUTLANGCHANGEREQUEST,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use layout_names::{layout_country, layout_name};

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
    /// The layout's name, such as "French (Standard, AZERTY)"; empty when
    /// Windows' list has none.
    pub layout: String,
    /// What names the keyboard beside the language, its country such as "US",
    /// while two installed layouts share a language; see `keyboard_tag`.
    pub keyboard: Option<String>,
    /// Two or more keyboard layouts are installed.
    pub several: bool,
}

/// The language a layout's handle names: its low word.
fn language_of(layout_bits: usize) -> u16 {
    (layout_bits & 0xFFFF) as u16
}

/// The name of the keyboard `at` among `layouts`, each a language and its
/// keyboard's country, in Windows' order: the country, numbered from 1 where
/// two of one language share it. `None` while no two layouts share a language,
/// as the language alone then tells them apart.
fn keyboard_tag(layouts: &[(u16, String)], at: usize) -> Option<String> {
    let (language, country) = layouts.get(at)?;
    let paired = layouts.iter().enumerate().any(|(place, (other, _))| layouts[..place].iter().any(|(held, _)| held == other));
    if !paired {
        return None;
    }
    let alike = |held: &&(u16, String)| held.0 == *language && held.1 == *country;
    let shared = layouts.iter().filter(alike).count() > 1;
    let number = layouts[..=at].iter().filter(alike).count();
    Some(if shared || country.is_empty() { format!("{country}{number}") } else { country.clone() })
}

/// The layout after `current` in `layouts`, round to the first; `None` when
/// there is no other.
fn next_after(layouts: &[usize], current: usize) -> Option<usize> {
    let after = layouts.iter().position(|layout| *layout == current).map_or(0, |place| place + 1);
    let next = *layouts.get(after % layouts.len().max(1))?;
    (next != current).then_some(next)
}

/// The installed keyboard layouts' handles, in Windows' order.
fn installed() -> Vec<usize> {
    let mut layouts = [HKL::default(); MOST_LAYOUTS];
    // SAFETY: fills at most the slice's length.
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
    layouts.iter().take(count.max(0) as usize).map(|layout| layout.0 as usize).collect()
}

fn class_is(window: HWND, name: &str) -> bool {
    let mut class = [0u16; 64];
    // SAFETY: writes at most the buffer's length into it.
    let length = unsafe { GetClassNameW(window, &mut class) };
    class.get(..length.max(0) as usize).is_some_and(|class| class.iter().copied().eq(name.encode_utf16()))
}

/// The window the person types into for `window`: itself, or its
/// `CoreWindow` child for a Store app's frame.
fn input_window(window: HWND) -> HWND {
    if !class_is(window, "ApplicationFrameWindow") {
        return window;
    }
    // SAFETY: a lookup among the window's children by class.
    unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) }.unwrap_or(window)
}

/// The input method window `window` owns, when there is one.
fn owned_input_method_window(window: HWND) -> Option<HWND> {
    let mut last = None;
    loop {
        // SAFETY: a walk of the top-level windows of one class.
        let found = unsafe { FindWindowExW(None, last, w!("IME"), PCWSTR::null()) }.ok()?;
        // SAFETY: reads a window's owner.
        if unsafe { GetWindow(found, GW_OWNER) }.is_ok_and(|owner| owner == window) {
            return Some(found);
        }
        last = Some(found);
    }
}

/// The thread whose layout the person types into in `window`.
fn input_thread(window: HWND) -> u32 {
    let mut target = input_window(window);
    if class_is(target, "ConsoleWindowClass") {
        target = owned_input_method_window(target).unwrap_or(target);
    }
    // SAFETY: reads the window's thread; no process id is asked.
    unsafe { GetWindowThreadProcessId(target, None) }
}

/// The layout of the window in front and the window; `None` with nothing in
/// front.
fn front_layout() -> Option<(HWND, usize)> {
    // SAFETY: reads the foreground window, which may be none.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    // SAFETY: reads the layout of a thread by its id; any id is accepted.
    let layout = unsafe { GetKeyboardLayout(input_thread(window)) };
    Some((window, layout.0 as usize))
}

/// What asking for the next layout did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutSwitch {
    /// Asked for, or there is nothing to ask.
    Done,
    /// The window in front, by its handle bits, refuses Hexway's messages, as
    /// one run as administrator does.
    Refused(isize),
}

/// Ask the window in front to take the next installed layout, as Windows'
/// own switch does: posted, never waited on. The window keeps the focus.
pub fn switch_keyboard_layout() -> LayoutSwitch {
    let Some((window, current)) = front_layout() else {
        return LayoutSwitch::Done;
    };
    let Some(next) = next_after(&installed(), current) else {
        return LayoutSwitch::Done;
    };
    let target = input_window(window);
    // SAFETY: posts to the window's queue and returns at once; the layout
    // goes by its handle.
    let posted = unsafe { PostMessageW(Some(target), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next as isize)) };
    // SAFETY: reads this thread's last error right after a failed post.
    let refused = posted.is_err() && unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    if refused { LayoutSwitch::Refused(window.0 as isize) } else { LayoutSwitch::Done }
}

/// The locale name of `language`, NUL-terminated, when Windows knows it.
fn locale_name(language: u16) -> Option<[u16; NAME_ROOM]> {
    let mut locale = [0u16; NAME_ROOM];
    // SAFETY: writes at most the buffer's length.
    let length = unsafe { LCIDToLocaleName(u32::from(language), Some(&mut locale), 0) };
    (length > 0).then_some(locale)
}

/// A locale string of `locale` (NUL-terminated), when Windows has one.
fn locale_text(locale: &[u16], kind: u32) -> Option<String> {
    let mut text = [0u16; TEXT_ROOM];
    // SAFETY: a NUL-terminated locale name and a buffer of known length.
    let length = unsafe { GetLocaleInfoEx(PCWSTR(locale.as_ptr()), kind, Some(&mut text)) };
    let length = usize::try_from(length).ok().filter(|length| *length > 1)?;
    Some(String::from_utf16_lossy(&text[..length - 1]))
}

/// The layout handle of the window in front, a plain query; `None` with
/// nothing in front.
pub fn foreground_layout() -> Option<usize> {
    front_layout().map(|(_, layout)| layout)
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
    let (_, layout) = front_layout().filter(|(_, layout)| *layout != 0)?;
    let locale = locale_name(language_of(layout))?;
    let layouts = installed();
    let keyboards: Vec<(u16, String)> = layouts.iter().map(|layout| (language_of(*layout), layout_country(*layout))).collect();
    let keyboard = layouts.iter().position(|held| *held == layout).and_then(|at| keyboard_tag(&keyboards, at));
    Some(InputLanguage {
        letters: locale_text(&locale, LOCALE_SISO639LANGNAME2)?.to_uppercase(),
        name: locale_text(&locale, LOCALE_SLOCALIZEDDISPLAYNAME)?,
        layout: layout_name(layout),
        keyboard,
        several: layouts.len() > 1,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{keyboard_tag, language_of, next_after};

    #[test]
    fn a_layout_names_its_language_in_its_low_word() {
        assert_eq!(language_of(0x040C_040C), 0x040C);
        assert_eq!(language_of(0xF020_0409), 0x0409);
    }

    #[test]
    fn keyboards_are_named_by_country_only_while_two_share_a_language() {
        let tags = |layouts: &[(u16, &str)]| {
            let held: Vec<(u16, String)> = layouts.iter().map(|(language, country)| (*language, (*country).to_owned())).collect();
            (0..held.len()).map(|at| keyboard_tag(&held, at).unwrap_or_default()).collect::<Vec<_>>()
        };
        let (english, french) = (0x0409, 0x040C);
        assert_eq!(tags(&[(english, "FR"), (english, "US"), (french, "FR")]), ["FR", "US", "FR"], "all of them");
        assert_eq!(tags(&[(english, "US"), (french, "FR")]), ["", ""], "the language is enough");
        assert_eq!(tags(&[(english, "US"), (english, "US"), (english, "GB")]), ["US1", "US2", "GB"]);
        assert_eq!(tags(&[(english, ""), (english, "US")]), ["1", "US"], "a country Windows cannot name");
        assert_eq!(keyboard_tag(&[], 0), None);
    }

    #[test]
    fn the_next_layout_goes_round_and_one_alone_has_none() {
        let layouts = [1, 2, 3];
        assert_eq!((next_after(&layouts, 1), next_after(&layouts, 3)), (Some(2), Some(1)));
        assert_eq!(next_after(&layouts, 9), Some(1), "one not listed goes to the first");
        assert_eq!((next_after(&[1], 1), next_after(&[], 1)), (None, None));
    }
}
