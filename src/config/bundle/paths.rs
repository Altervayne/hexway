//! Personal paths in a setup file: the exporter's profile folder, written as
//! `%USERPROFILE%` so the paths work under another person's profile. Every
//! value is rewritten where the profile folder stands as a whole part of a
//! path: a target of any kind but a link (`path:`, and `app:`, whose name is
//! a path for a program installed without a package), a run's program and
//! folder, a matcher's paths and app id, a hive member's `app`, and a label
//! or a name that spells one, a `\\?\` long path included. Each is expanded
//! where it is used. An argument, a window title and a link are written as
//! they are, and the review lists each that names the profile folder.

/// The prefix a long path starts with.
const LONG_PATH: &str = r"\\?\";

/// `value` of `key`, the profile folder `profile` written as
/// `%USERPROFILE%` wherever it is a whole part of a path in the value.
pub(super) fn portable_value(key: &str, value: &str, profile: Option<&str>) -> String {
    let Some(profile) = profile.map(|profile| profile.trim_end_matches(['\\', '/'])) else {
        return value.to_owned();
    };
    let link = key == "target" && value.get(..4).is_some_and(|kind| kind.eq_ignore_ascii_case("url:"));
    if profile.is_empty() || link || key == "title" || key.starts_with("argument.") {
        return value.to_owned();
    }
    without_profile(value, profile)
}

/// `text` with each `profile` in it that begins a path and ends at a
/// separator or the end written as `%USERPROFILE%`.
fn without_profile(text: &str, profile: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let wanted = profile.to_ascii_lowercase();
    let mut written = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(found) = lower[from..].find(&wanted) {
        let (start, end) = (from + found, from + found + wanted.len());
        let before = &text[..start];
        let begins = before.ends_with(LONG_PATH)
            || before.chars().next_back().is_none_or(|before| {
                !(before.is_alphanumeric() || matches!(before, '\\' | '/' | '.' | '_' | '-' | '%'))
            });
        let ends = matches!(text.as_bytes().get(end), None | Some(b'\\' | b'/'));
        written.push_str(&text[from..start]);
        written.push_str(if begins && ends { "%USERPROFILE%" } else { &text[start..end] });
        from = end;
    }
    written.push_str(&text[from..]);
    written
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::portable_value;

    const PROFILE: Option<&str> = Some(r"C:\Users\Lena");

    #[test]
    fn a_path_in_the_profile_becomes_portable_and_nothing_else_does() {
        assert_eq!(
            portable_value("target", r"path:c:\users\lena\Dev", PROFILE),
            r"path:%USERPROFILE%\Dev"
        );
        assert_eq!(
            portable_value("program", r"C:\Users\Lena\bin\x.exe", PROFILE),
            r"%USERPROFILE%\bin\x.exe"
        );
        assert_eq!(
            portable_value("folder", r"C:\Users\Lena", PROFILE),
            "%USERPROFILE%"
        );
        assert_eq!(
            portable_value("folder", r"C:\Users\Lena2\x", PROFILE),
            r"C:\Users\Lena2\x"
        );
        assert_eq!(
            portable_value("argument.1", r"C:\Users\Lena\x", PROFILE),
            r"C:\Users\Lena\x"
        );
        assert_eq!(
            portable_value("target", r"url:C:\Users\Lena", PROFILE),
            r"url:C:\Users\Lena"
        );
        assert_eq!(
            portable_value("app", r"app:C:\Users\Lena\Apps\x.exe", PROFILE),
            r"app:%USERPROFILE%\Apps\x.exe"
        );
        assert_eq!(
            portable_value("app", "app:Microsoft.WindowsTerminal", PROFILE),
            "app:Microsoft.WindowsTerminal"
        );
        assert_eq!(
            portable_value("label", r"Notes in C:\Users\Lena\Notes", PROFILE),
            r"Notes in %USERPROFILE%\Notes"
        );
        assert_eq!(
            portable_value("title", r"C:\Users\Lena - Explorer", PROFILE),
            r"C:\Users\Lena - Explorer"
        );
        assert_eq!(
            portable_value("label", r"D:\C:\Users\Lena", PROFILE),
            r"D:\C:\Users\Lena"
        );
        assert_eq!(
            portable_value("target", r"app:C:\Users\Lena\Apps\Stremio\stremio.exe", PROFILE),
            r"app:%USERPROFILE%\Apps\Stremio\stremio.exe"
        );
        assert_eq!(
            portable_value("program", r"\\?\C:\Users\Lena\bin\x.exe", PROFILE),
            r"\\?\%USERPROFILE%\bin\x.exe"
        );
        assert_eq!(
            portable_value("match_aumid", r"C:\Users\Lena\Apps\x.exe", PROFILE),
            r"%USERPROFILE%\Apps\x.exe"
        );
        assert_eq!(
            portable_value("target", r"url:file:///C:\Users\Lena\x.txt", PROFILE),
            r"url:file:///C:\Users\Lena\x.txt"
        );
        assert_eq!(portable_value("program", "x.exe", None), "x.exe");
    }
}
