//! Personal paths in a setup file: the exporter's profile folder, written as
//! `%USERPROFILE%` so the paths work under another person's profile. Only
//! values that are paths are rewritten, and only where the profile folder is
//! a whole part of the path; arguments are never touched.

/// The keys whose values are paths.
const PATH_KEYS: [&str; 6] = [
    "target",
    "target_path",
    "program",
    "folder",
    "match_process_path",
    "match_explorer_folder",
];

/// `value` of `key`, the profile folder `profile` written as
/// `%USERPROFILE%` when the value is a path that lies in it.
pub(super) fn portable_value(key: &str, value: &str, profile: Option<&str>) -> String {
    let Some(profile) = profile.map(|profile| profile.trim_end_matches(['\\', '/'])) else {
        return value.to_owned();
    };
    if profile.is_empty() || !PATH_KEYS.contains(&key) {
        return value.to_owned();
    }
    let (prefix, path) = match key {
        "target" => match value.get(..5) {
            Some(head) if head.eq_ignore_ascii_case("path:") => value.split_at(5),
            _ => return value.to_owned(),
        },
        _ => ("", value),
    };
    let inside = path
        .get(..profile.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(profile))
        && matches!(
            path.as_bytes().get(profile.len()),
            None | Some(b'\\' | b'/')
        );
    if inside {
        format!("{prefix}%USERPROFILE%{}", &path[profile.len()..])
    } else {
        value.to_owned()
    }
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
        assert_eq!(portable_value("program", "x.exe", None), "x.exe");
    }
}
