//! One logical line read as `name *(";" param) ":" value`. Names compare
//! without case; a parameter value may be quoted and then hold `:`, `;` and
//! `,`; the value starts after the first unquoted `:`. Text values unescape
//! the five escapes RFC 5545 defines and keep any other backslash as written.

/// A property as written: its name in capitals, its parameters, its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentLine {
    pub name: String,
    /// Each parameter's name in capitals and its value, quotes removed.
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl ContentLine {
    /// The value of parameter `name`, given in capitals.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(param, _)| param == name)
            .map(|(_, value)| value.as_str())
    }
}

fn is_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '-'
}

/// The property `line` holds, or `None` when it has no unquoted `:` or no
/// name.
pub fn parse_content_line(line: &str) -> Option<ContentLine> {
    let name_end = line.find(|character: char| !is_name_character(character))?;
    if name_end == 0 {
        return None;
    }
    let name = line[..name_end].to_ascii_uppercase();
    let mut rest = &line[name_end..];
    let mut params = Vec::new();
    while let Some(after) = rest.strip_prefix(';') {
        let equals = after.find('=')?;
        let param_name = after[..equals].trim().to_ascii_uppercase();
        let mut cursor = &after[equals + 1..];
        let mut value = String::new();
        loop {
            if let Some(quoted) = cursor.strip_prefix('"') {
                let close = quoted.find('"')?;
                value.push_str(&quoted[..close]);
                cursor = &quoted[close + 1..];
            } else {
                let end = cursor.find([';', ':', ','])?;
                value.push_str(&cursor[..end]);
                cursor = &cursor[end..];
            }
            match cursor.strip_prefix(',') {
                Some(next) => {
                    value.push(',');
                    cursor = next;
                }
                None => break,
            }
        }
        params.push((param_name, value));
        rest = cursor;
    }
    let value = rest.strip_prefix(':')?;
    Some(ContentLine {
        name,
        params,
        value: value.to_owned(),
    })
}

/// A text value unescaped: `\\`, `\;`, `\,`, `\n` and `\N`.
pub fn unescape_text(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('n' | 'N') => text.push('\n'),
            Some(escaped @ ('\\' | ';' | ',')) => text.push(escaped),
            Some(other) => {
                text.push('\\');
                text.push(other);
            }
            None => text.push('\\'),
        }
    }
    text
}

/// Text from a file made safe to lay out: control characters other than a
/// line break, and the marks that reorder text, become spaces; then the text
/// is cut to `limit` characters.
pub fn cleaned_text(text: &str, limit: usize) -> String {
    text.chars()
        .take(limit)
        .map(|character| {
            let reorders = matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
            if reorders || (character.is_control() && character != '\n') {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{cleaned_text, parse_content_line, unescape_text};

    #[test]
    fn quoted_parameters_may_hold_the_marks_that_end_others() {
        let line = parse_content_line(
            "dtstart;TZID=\"Paris: Romance; Time\";VALUE=DATE-TIME:20261005T100000",
        )
        .expect("a property");
        assert_eq!(line.name, "DTSTART");
        assert_eq!(line.param("TZID"), Some("Paris: Romance; Time"));
        assert_eq!(line.param("VALUE"), Some("DATE-TIME"));
        assert_eq!(line.value, "20261005T100000");
        let listed = parse_content_line("X;MEMBER=\"a\",\"b:c\":v:w").expect("a property");
        assert_eq!(listed.param("MEMBER"), Some("a,b:c"));
        assert_eq!(listed.value, "v:w");
    }

    #[test]
    fn a_line_with_no_colon_or_no_name_is_not_a_property() {
        assert!(parse_content_line("SUMMARY no colon").is_none());
        assert!(parse_content_line(":value").is_none());
        assert!(parse_content_line("X;P=\"open:value").is_none());
        assert!(parse_content_line("X;P:value").is_none());
        let empty = parse_content_line("SUMMARY:").expect("a property");
        assert_eq!(empty.value, "");
    }

    #[test]
    fn text_unescapes_and_keeps_placeholders_and_odd_escapes_as_written() {
        assert_eq!(
            unescape_text(r"Standup\, room 4\; {name}\nline\\two \x"),
            "Standup, room 4; {name}\nline\\two \\x"
        );
        assert_eq!(unescape_text("end\\"), "end\\");
    }

    #[test]
    fn cleaning_drops_controls_and_reordering_marks_and_caps_the_length() {
        assert_eq!(cleaned_text("a\u{202E}b\u{7}c\nd", 100), "a b c\nd");
        assert_eq!(cleaned_text("\u{e9}\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
    }
}
