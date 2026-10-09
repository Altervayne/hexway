//! Windows' preferred display languages, the display language first: the list
//! `auto` walks for the first language Hexway has a catalog for. Windows
//! applies a display language change at the next sign-in, so the list is read
//! when it is needed and nothing listens for it.

// -- Windows Imports --
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

/// The tags of the person's preferred UI languages, in Windows' order. A
/// failure is an empty list, said once on stderr.
pub fn preferred_ui_languages() -> Vec<String> {
    let mut count = 0u32;
    let mut length = 0u32;
    // SAFETY: the first call writes only the two counters.
    let sized =
        unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length) };
    if let Err(error) = sized {
        eprintln!("hexway: the Windows display languages could not be read: {error}");
        return Vec::new();
    }
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: the buffer holds exactly the length the first call asked for.
    let filled = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut length,
        )
    };
    if let Err(error) = filled {
        eprintln!("hexway: the Windows display languages could not be read: {error}");
        return Vec::new();
    }
    split_multi_string(&buffer[..(length as usize).min(buffer.len())])
}

/// A list of NUL-terminated strings ending in an empty one.
fn split_multi_string(units: &[u16]) -> Vec<String> {
    units
        .split(|unit| *unit == 0)
        .take_while(|tag| !tag.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{preferred_ui_languages, split_multi_string};

    #[test]
    fn a_multi_string_splits_at_each_terminator_and_stops_at_the_empty_one() {
        let units: Vec<u16> = "fr-FR\0en-US\0\0".encode_utf16().collect();
        assert_eq!(split_multi_string(&units), ["fr-FR", "en-US"]);
        assert!(split_multi_string(&[0, 0]).is_empty());
    }

    #[test]
    fn windows_lists_at_least_its_display_language() {
        let languages = preferred_ui_languages();
        assert!(!languages.is_empty());
        assert!(languages.iter().all(|tag| tag.len() >= 2 && tag.is_ascii()));
    }
}
