//! The command-line quoter: arguments joined so the Microsoft C runtime splits
//! them back into the same arguments.

// -- Crate Imports --
use super::launch::LaunchRequest;

// ##########
// # Quoter #
// ##########

/// The shell route's parameters for `request`: quoted by the C runtime rules,
/// or joined as written when it carries its own quotes.
pub(super) fn shell_parameters(request: &LaunchRequest) -> String {
    if request.verbatim_arguments {
        request.arguments.join(" ")
    } else {
        quote_arguments(&request.arguments)
    }
}

/// Join arguments into one command line that the Microsoft C runtime splits
/// back into the same arguments: an argument is quoted when it is empty or holds
/// a space or a tab, a quote inside it is escaped, and backslashes are doubled
/// only where a quote follows them.
pub(super) fn quote_arguments(arguments: &[String]) -> String {
    let mut line = String::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        let quoted = argument.is_empty() || argument.contains([' ', '\t']);
        if quoted {
            line.push('"');
        }
        let mut backslashes = 0;
        for character in argument.chars() {
            if character == '\\' {
                backslashes += 1;
            } else {
                if character == '"' {
                    line.extend(std::iter::repeat_n('\\', backslashes + 1));
                }
                backslashes = 0;
            }
            line.push(character);
        }
        if quoted {
            line.extend(std::iter::repeat_n('\\', backslashes));
            line.push('"');
        }
    }
    line
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::quote_arguments;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    use windows::core::PCWSTR;

    fn quoted(arguments: &[&str]) -> String {
        let owned: Vec<String> = arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        quote_arguments(&owned)
    }

    #[test]
    fn plain_arguments_are_joined_as_they_are() {
        assert_eq!(quoted(&["/r", "/t", "0"]), "/r /t 0");
        assert_eq!(quoted(&[]), "");
        assert_eq!(quoted(&[r"a\\b"]), r"a\\b");
    }

    #[test]
    fn the_documented_examples_round_trip() {
        // The inverses of the parsing table in the C runtime's documentation.
        assert_eq!(quoted(&["a b c", "d", "e"]), r#""a b c" d e"#);
        assert_eq!(quoted(&[r#"ab"c"#, "\\", "d"]), r#"ab\"c \ d"#);
        assert_eq!(quoted(&[r"a\\\b", "de fg", "h"]), r#"a\\\b "de fg" h"#);
        assert_eq!(quoted(&[r#"a\"b"#, "c", "d"]), r#"a\\\"b c d"#);
        assert_eq!(quoted(&[r"a\\b c", "d", "e"]), r#""a\\b c" d e"#);
    }

    #[test]
    fn empty_arguments_and_trailing_backslashes_survive_quoting() {
        assert_eq!(quoted(&["", "x"]), r#""" x"#);
        assert_eq!(quoted(&[r"C:\Program Files\"]), r#""C:\Program Files\\""#);
        assert_eq!(quoted(&["tab\there"]), "\"tab\there\"");
    }

    /// The arguments Windows splits `line` into, after a program name.
    fn split_by_windows(line: &str) -> Vec<String> {
        let full: Vec<u16> = format!("program.exe {line}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut count = 0i32;
        // SAFETY: `full` is NUL-terminated and outlives the call; the returned
        // array is read within its count, then freed once.
        unsafe {
            let arguments = CommandLineToArgvW(PCWSTR(full.as_ptr()), &mut count);
            assert!(!arguments.is_null());
            let split = (1..count as usize)
                .map(|index| String::from_utf16_lossy((*arguments.add(index)).as_wide()))
                .collect();
            LocalFree(Some(HLOCAL(arguments.cast())));
            split
        }
    }

    #[test]
    fn random_arguments_round_trip_through_the_windows_splitter() {
        let alphabet = ['a', ' ', '\t', '"', '\\', '\u{E9}', 'b', '\n'];
        let mut seed = 0x9E37_79B9_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize
        };
        for _ in 0..20_000 {
            let arguments: Vec<String> = (0..1 + next() % 4)
                .map(|_| {
                    (0..next() % 7)
                        .map(|_| alphabet[next() % alphabet.len()])
                        .collect()
                })
                .collect();
            let line = quote_arguments(&arguments);
            assert_eq!(split_by_windows(&line), arguments, "{line:?}");
        }
    }
}
