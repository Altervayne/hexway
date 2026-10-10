//! Arguments as one line in an editor field and as numbered keys in the file.
//! An argument holding a space is shown in double quotes; a typed line splits
//! at spaces outside quotes, and a pair of quotes keeps an empty argument.
//! Joining then splitting gives back the same arguments.

/// `arguments` as one line, each holding a space in double quotes.
pub fn join_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| {
            if argument.is_empty() || argument.contains(' ') {
                format!("\"{argument}\"")
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A typed line as arguments: split at spaces outside double quotes, the
/// quotes taken off. An unclosed quote runs to the end of the line.
pub fn split_arguments(line: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for character in line.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ' ' if !quoted => {
                if started {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started {
        arguments.push(current);
    }
    arguments
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{join_arguments, split_arguments};

    #[test]
    fn joining_then_splitting_gives_back_the_same_arguments() {
        let samples: [&[&str]; 4] = [
            &["--new-window", "F:\\Dev\\hexway"],
            &["C:\\Program Files\\x", "-a", ""],
            &[],
            &["one two", "three"],
        ];
        for sample in samples {
            let owned: Vec<String> = sample.iter().map(|text| (*text).to_owned()).collect();
            assert_eq!(
                split_arguments(&join_arguments(&owned)),
                owned,
                "{sample:?}"
            );
        }
    }

    #[test]
    fn a_line_splits_at_spaces_outside_quotes() {
        assert_eq!(
            split_arguments("  -a  \"b c\" d"),
            ["-a".to_owned(), "b c".to_owned(), "d".to_owned()]
        );
        assert_eq!(
            split_arguments("\"unclosed tail"),
            ["unclosed tail".to_owned()]
        );
        assert!(split_arguments("   ").is_empty());
    }
}
