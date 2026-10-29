//! What a program on disk says about itself in its version resource: the
//! file version, as Explorer's Properties show it, and the names it gives
//! itself (its file description and product name). Setup reads the
//! installed `hexway.exe`'s version this way; the resource wins over the
//! install record when the two disagree. The names are read in the display
//! language's translation when the resource carries one, else in its first,
//! then in the other string tables Explorer tries. No length the resource
//! reports is read past the resource's own end.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

/// The fixed part's signature.
const FIXED_SIGNATURE: u32 = 0xFEEF_04BD;

/// The bits of a language id that name the language, its region left out.
const PRIMARY_LANGUAGE: u16 = 0x03FF;
/// US English, and the Unicode, Windows-1252 and neutral code pages: the
/// string tables tried when the translation table's own gives nothing.
const US_ENGLISH: u16 = 0x0409;
const UNICODE: u16 = 0x04B0;
const WESTERN: u16 = 0x04E4;
const NEUTRAL: u16 = 0x0000;

/// The names a program's version resource gives it, as written there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramStrings {
    pub description: Option<String>,
    pub product: Option<String>,
}

/// The file version of the program at `path`: major, minor, patch, build.
/// `None` for a missing file or one with no version resource.
pub fn program_version(path: &Path) -> Option<[u16; 4]> {
    let block = version_block(path)?;
    let (fixed, length) = query_value(&block, w!("\\"), false)?;
    if length < size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    // SAFETY: the query found a fixed part of at least its size inside
    // `block`; it is copied out unaligned.
    let information = unsafe { core::ptr::read_unaligned(fixed as *const VS_FIXEDFILEINFO) };
    if information.dwSignature != FIXED_SIGNATURE {
        return None;
    }
    let (high, low) = (information.dwFileVersionMS, information.dwFileVersionLS);
    Some([(high >> 16) as u16, high as u16, (low >> 16) as u16, low as u16])
}

/// The names the version resource of the program at `path` gives it, from
/// the translation the display language reads best, else from the first
/// string table of `string_tables` that names it. `None` for a missing file
/// or one with no version resource. Blocking file I/O: call it off the UI
/// thread, and never on a network path.
pub fn program_strings(path: &Path) -> Option<ProgramStrings> {
    let block = version_block(path)?;
    let translations: Vec<(u16, u16)> = query_value(&block, w!("\\VarFileInfo\\Translation"), false)
        .map(|(table, bytes)| {
            (0..bytes / 4)
                .map(|index| {
                    // SAFETY: the table holds `bytes` inside `block`, two
                    // words a translation; each word is read unaligned.
                    let word = |at: usize| unsafe { core::ptr::read_unaligned((table as *const u16).add(at)) };
                    (word(index * 2), word(index * 2 + 1))
                })
                .collect()
        })
        .unwrap_or_default();
    // SAFETY: no arguments; it only reads the user's display language.
    let picked = pick_translation(&translations, unsafe { GetUserDefaultUILanguage() });
    let named = |(language, code_page): (u16, u16)| {
        let value = |name: &str| {
            let query = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\{name}"));
            string_value(&block, &query)
        };
        ProgramStrings {
            description: value("FileDescription"),
            product: value("ProductName"),
        }
    };
    let says = |strings: &ProgramStrings| {
        [&strings.description, &strings.product].into_iter().flatten().any(|text| !text.trim().is_empty())
    };
    Some(string_tables(picked).into_iter().map(named).find(says).unwrap_or_default())
}

/// The string tables tried for a program's names, in order, as Explorer
/// tries them: the translation picked, then its language in the Unicode,
/// Windows-1252 and neutral code pages, then US English in the first two.
fn string_tables(picked: Option<(u16, u16)>) -> Vec<(u16, u16)> {
    let in_its_language = picked.into_iter().flat_map(|(language, _)| [UNICODE, WESTERN, NEUTRAL].map(|page| (language, page)));
    let mut tables: Vec<(u16, u16)> = Vec::new();
    for table in picked.into_iter().chain(in_its_language).chain([(US_ENGLISH, UNICODE), (US_ENGLISH, WESTERN)]) {
        if !tables.contains(&table) {
            tables.push(table);
        }
    }
    tables
}

/// The translation whose language is `display`, else the first of its
/// language in another region, else the first.
fn pick_translation(translations: &[(u16, u16)], display: u16) -> Option<(u16, u16)> {
    let same = |wanted: u16, mask: u16| translations.iter().find(|(language, _)| language & mask == wanted & mask);
    same(display, u16::MAX)
        .or_else(|| same(display, PRIMARY_LANGUAGE))
        .or(translations.first())
        .copied()
}

/// The version resource of the program at `path`, whole.
fn version_block(path: &Path) -> Option<Vec<u8>> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: a null-terminated path; no handle is asked for.
    let size = unsafe { GetFileVersionInfoSizeW(&name, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: the buffer holds exactly `size` bytes.
    unsafe { GetFileVersionInfoW(&name, None, size, block.as_mut_ptr().cast()) }.ok()?;
    Some(block)
}

/// Where the value `query` names sits in `block`, and how many bytes of it
/// lie there: the length the query reports (in characters for `text`, else
/// in bytes), never past the block's end. `None` when the block has no such
/// value.
fn query_value(block: &[u8], query: PCWSTR, text: bool) -> Option<(*const core::ffi::c_void, usize)> {
    let mut value: *mut core::ffi::c_void = core::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: the query is null-terminated and the answer points into
    // `block`, which outlives every read of it.
    let found = unsafe { VerQueryValueW(block.as_ptr().cast(), query, &mut value, &mut length) };
    if !found.as_bool() {
        return None;
    }
    let reported = length as usize * if text { 2 } else { 1 };
    let value = value as *const core::ffi::c_void;
    Some((value, bytes_inside(block, value, reported)?))
}

/// How many of `length` bytes from `value` lie inside `block`; `None` when
/// `value` points outside it.
fn bytes_inside(block: &[u8], value: *const core::ffi::c_void, length: usize) -> Option<usize> {
    let offset = (value as usize).checked_sub(block.as_ptr() as usize).filter(|offset| *offset < block.len())?;
    Some(length.min(block.len() - offset))
}

/// The text value `query` names in `block`, its terminating null left off;
/// `None` when the block has none.
fn string_value(block: &[u8], query: &HSTRING) -> Option<String> {
    let (text, bytes) = query_value(block, PCWSTR(query.as_ptr()), true)?;
    let units: Vec<u16> = (0..bytes / 2)
        // SAFETY: each unit lies inside `block`, read unaligned.
        .map(|at| unsafe { core::ptr::read_unaligned((text as *const u16).add(at)) })
        .take_while(|unit| *unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{bytes_inside, pick_translation, program_strings, program_version, string_tables};

    /// A file every Windows has: Notepad can be removed.
    fn kernel() -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var_os("SystemRoot").expect("Windows' folder")).join(r"System32\kernel32.dll")
    }

    #[test]
    fn a_missing_program_or_one_without_a_version_has_none() {
        let missing = std::env::temp_dir().join(format!("hexway-version-missing-{}.exe", std::process::id()));
        assert_eq!(program_version(&missing), None);
        assert_eq!(program_strings(&missing), None);
        let text = std::env::temp_dir().join(format!("hexway-version-text-{}.txt", std::process::id()));
        std::fs::write(&text, b"not a program").expect("scratch");
        assert_eq!(program_version(&text), None);
        assert_eq!(program_strings(&text), None);
        let _ = std::fs::remove_file(&text);
    }

    #[test]
    fn a_system_program_says_its_version() {
        // A program with no manifest is told an older Windows major version,
        // so only the build is checked.
        let version = program_version(&kernel()).expect("kernel32 carries a version");
        assert!(version[2] > 0, "{version:?}");
    }

    #[test]
    fn a_system_program_names_itself() {
        let strings = program_strings(&kernel()).expect("kernel32 carries its names");
        let description = strings.description.expect("a description");
        assert!(!description.trim().is_empty() && !description.contains('\0'), "{description:?}");
    }

    #[test]
    fn a_value_never_reaches_past_its_block() {
        let block = [0u8; 16];
        let at = |offset: usize| block[offset..].as_ptr().cast::<core::ffi::c_void>();
        assert_eq!(bytes_inside(&block, at(12), 64), Some(4), "a length past the end is cut at it");
        assert_eq!(bytes_inside(&block, at(4), 8), Some(8), "a length inside is kept");
        assert_eq!(bytes_inside(&block, at(15), 2), Some(1));
        let other = [0u8; 4];
        assert_eq!(bytes_inside(&block, other.as_ptr().cast(), 4), None, "a value outside the block");
        assert_eq!(bytes_inside(&block, core::ptr::null(), 4), None);
    }

    #[test]
    fn a_program_s_names_are_looked_for_in_its_language_s_other_code_pages_then_in_us_english() {
        let french = string_tables(Some((0x040C, 0x04E4)));
        let expected = [(0x040C, 0x04E4), (0x040C, 0x04B0), (0x040C, 0x0000), (0x0409, 0x04B0), (0x0409, 0x04E4)];
        assert_eq!(french, expected, "{french:x?}");
        let english = string_tables(Some((0x0409, 0x04B0)));
        assert_eq!(english, [(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0409, 0x0000)], "each once");
        assert_eq!(string_tables(None), [(0x0409, 0x04B0), (0x0409, 0x04E4)], "no translation table");
    }

    #[test]
    fn the_display_language_s_translation_wins_then_its_language_then_the_first() {
        const ENGLISH: (u16, u16) = (0x0409, 0x04B0);
        const FRENCH: (u16, u16) = (0x040C, 0x04B0);
        const CANADIAN_FRENCH: u16 = 0x0C0C;
        assert_eq!(pick_translation(&[ENGLISH, FRENCH], 0x040C), Some(FRENCH));
        assert_eq!(pick_translation(&[ENGLISH, FRENCH], CANADIAN_FRENCH), Some(FRENCH), "the language in another region");
        assert_eq!(pick_translation(&[ENGLISH, FRENCH], 0x0407), Some(ENGLISH), "the first");
        assert_eq!(pick_translation(&[], 0x0409), None);
    }
}
