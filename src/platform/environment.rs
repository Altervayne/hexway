//! `%VAR%` expansion at use, with std alone. A reference to a variable that is
//! not set stays as written, as Windows leaves it, so a path that names a
//! missing variable fails visibly instead of collapsing into another path.

/// Replace every `%NAME%` whose variable is set with its value.
pub(super) fn expand_environment_variables(text: &str) -> String {
    expand_with(text, |name| {
        std::env::var_os(name).map(|value| value.to_string_lossy().into_owned())
    })
}

/// The expansion with an injected lookup.
fn expand_with(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut expanded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        expanded.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(length) = after.find('%') else {
            expanded.push_str(&rest[start..]);
            return expanded;
        };
        let name = &after[..length];
        match (!name.is_empty()).then(|| lookup(name)).flatten() {
            Some(value) => {
                expanded.push_str(&value);
                rest = &after[length + 1..];
            }
            None => {
                // Keep the first `%` and look for a reference from the second
                // one on, as `%%PATH%` still expands its `%PATH%`.
                expanded.push('%');
                rest = after;
            }
        }
    }
    expanded.push_str(rest);
    expanded
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::expand_with;

    fn lookup(name: &str) -> Option<String> {
        match name.to_ascii_uppercase().as_str() {
            "USERPROFILE" => Some(r"C:\Users\me".to_owned()),
            "EMPTY" => Some(String::new()),
            _ => None,
        }
    }

    #[test]
    fn known_variables_expand_and_unknown_ones_stay_as_written() {
        assert_eq!(
            expand_with(r"%USERPROFILE%\Dev", lookup),
            r"C:\Users\me\Dev"
        );
        assert_eq!(
            expand_with(r"%userprofile%\Dev", lookup),
            r"C:\Users\me\Dev"
        );
        assert_eq!(expand_with(r"%NOPE%\Dev", lookup), r"%NOPE%\Dev");
        assert_eq!(expand_with("a%EMPTY%b", lookup), "ab");
        assert_eq!(expand_with("plain", lookup), "plain");
    }

    #[test]
    fn doubled_and_unterminated_percent_signs_stay() {
        assert_eq!(expand_with("100%%", lookup), "100%%");
        assert_eq!(expand_with("50% off", lookup), "50% off");
        assert_eq!(expand_with("%%USERPROFILE%", lookup), r"%C:\Users\me");
        assert_eq!(expand_with("%", lookup), "%");
    }

    #[test]
    fn mixed_references_expand_as_windows_expands_them() {
        // Each pair is what `ExpandEnvironmentStringsW` returned for the input
        // with HXQA set to "<v>", HXQA_E set and empty, and NOPE unset.
        let lookup = |name: &str| match name.to_ascii_uppercase().as_str() {
            "HXQA" => Some("<v>".to_owned()),
            "HXQA_E" => Some(String::new()),
            _ => None,
        };
        let cases = [
            ("%HXQA%%NOPE%%hxqa%%%===", "<v>%NOPE%<v>%%==="),
            ("=%%%%hxqa% %hxqa%=", "=%%%<v> <v>="),
            ("HXQA%hxqa%x x%HXQA%", "HXQA<v>x x<v>"),
            ("%HXQA_E%x%HXQA%%NOPE%", "x<v>%NOPE%"),
            ("= % %%", "= % %%"),
            ("x%hxqa%%NOPE%HXQA", "x<v>%NOPE%HXQA"),
            ("HXQA%%%%%HXQA_E%%HXQA_E%%%=", "HXQA%%%%%%="),
            ("%HXQA% %%%%hxqa%%hxqa%", "<v> %%%<v><v>"),
            ("%hxqa%%% %%HXQA_E%%HXQA_E%%HXQA_E%", "<v>%% %"),
            ("HXQA%HXQA_E%", "HXQA"),
            ("= %x%%%NOPE%%NOPE%", "= %x%%%NOPE%%NOPE%"),
            ("%%%HXQA_E%%%", "%%%%"),
            ("%NOPE%%HXQA_E% ", "%NOPE% "),
            ("%hxqa%%NOPE%%NOPE%", "<v>%NOPE%%NOPE%"),
            ("%HXQA%%%%NOPE%%HXQA%%hxqa%", "<v>%%%NOPE%<v><v>"),
            ("%HXQA%%%%hxqa%%  ", "<v>%%<v>%  "),
            ("=%%HXQA_E%=xx", "=%=xx"),
            ("=HXQA==%hxqa%", "=HXQA==<v>"),
            ("%NOPE%==HXQA%NOPE%", "%NOPE%==HXQA%NOPE%"),
            ("%% HXQA HXQA", "%% HXQA HXQA"),
            (" %HXQA_E%%% ", " %% "),
            ("%NOPE%=%NOPE%%%%HXQA_E%%", "%NOPE%=%NOPE%%%%"),
            ("x%% %HXQA_E%", "x%% "),
            ("%hxqa%x%HXQA%%HXQA%%hxqa%", "<v>x<v><v><v>"),
            ("HXQA%HXQA_E%x%HXQA_E%", "HXQAx"),
            ("%NOPE%%NOPE%=", "%NOPE%%NOPE%="),
            ("%hxqa%%hxqa%", "<v><v>"),
            ("=%HXQA_E%%HXQA%x%hxqa%%NOPE%%", "=<v>x<v>%NOPE%%"),
            ("%%hxqa%x", "%<v>x"),
            ("%%x", "%%x"),
            ("x =HXQA%HXQA%", "x =HXQA<v>"),
            (
                "%HXQA_E%%HXQA_E%%%%hxqa%%HXQA%%HXQA_E%%hxqa%",
                "%%<v><v><v>",
            ),
            ("xx%hxqa%%HXQA%%NOPE%%%HXQA%", "xx<v><v>%NOPE%%<v>"),
            ("%NOPE%%%HXQA", "%NOPE%%%HXQA"),
            ("%%NOPE%%HXQA_E%%x", "%%NOPE%%x"),
            ("%NOPE%x%%HXQA", "%NOPE%x%%HXQA"),
        ];
        for (text, expanded) in cases {
            assert_eq!(expand_with(text, lookup), expanded, "{text:?}");
        }
    }
}
