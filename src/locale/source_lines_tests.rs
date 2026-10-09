//! Reading the source the way the stray-English guard needs it: every line
//! of a file, with test items, comments, attributes and the calls whose text
//! goes to the error stream (`eprintln!`, a panic's message, a `Display` for
//! an error) left out, and the string literals on each line.

/// The macros and calls whose text goes to the error stream, never the screen.
const STDERR_CALLS: [&str; 9] = [
    "eprintln!(",
    "panic!(",
    "unreachable!(",
    ".expect(",
    "assert!(",
    "assert_eq!(",
    "assert_ne!(",
    "debug_assert",
    "write!(formatter",
];

/// `line` with the inside of its string and character literals and any
/// comment after the code blanked, so brackets inside them never count.
fn code_only(line: &str) -> String {
    let characters: Vec<char> = line.chars().collect();
    let mut code = String::with_capacity(line.len());
    let mut in_string = false;
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if in_string {
            match character {
                '\\' => index += 1,
                '"' => {
                    in_string = false;
                    code.push('"');
                }
                _ => code.push(' '),
            }
        } else if character == '"' {
            in_string = true;
            code.push('"');
        } else if character == '/' && characters.get(index + 1) == Some(&'/') {
            break;
        } else if character == '\''
            && characters.get(index + 2) == Some(&'\'')
            && matches!(
                characters.get(index + 1),
                Some('{' | '}' | '(' | ')' | '[' | ']')
            )
        {
            code.push_str("' '");
            index += 2;
        } else {
            code.push(character);
        }
        index += 1;
    }
    code
}

/// How far `code` opens `open` past `close`.
fn depth(code: &str, open: char, close: char) -> i32 {
    code.chars().fold(0, |depth, character| match character {
        _ if character == open => depth + 1,
        _ if character == close => depth - 1,
        _ => depth,
    })
}

/// Every line of `contents` a person might read text from, with its number.
pub(super) fn shown_lines(contents: &str) -> Vec<(usize, &str)> {
    let lines: Vec<&str> = contents.lines().collect();
    let mut shown = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim_start();
        let code = code_only(lines[index]);
        if trimmed.starts_with("#[cfg(test)]") {
            // The item it marks: its other attributes, then a line ending
            // in `;`, or a block to the brace that closes it.
            index += 1;
            while index < lines.len() && lines[index].trim_start().starts_with("#[") {
                index += 1;
            }
            let mut open = 0;
            while index < lines.len() {
                let code = code_only(lines[index]);
                open += depth(&code, '{', '}');
                index += 1;
                if open <= 0 && (code.contains('}') || code.trim_end().ends_with(';')) {
                    break;
                }
            }
            continue;
        }
        if trimmed.starts_with("#[") {
            let mut open = depth(&code, '[', ']');
            index += 1;
            while open > 0 && index < lines.len() {
                open += depth(&code_only(lines[index]), '[', ']');
                index += 1;
            }
            continue;
        }
        if trimmed.starts_with("//") {
            index += 1;
            continue;
        }
        if let Some(at) = STDERR_CALLS.iter().find_map(|call| code.find(call)) {
            let mut open = depth(&code[at..], '(', ')');
            index += 1;
            while open > 0 && index < lines.len() {
                open += depth(&code_only(lines[index]), '(', ')');
                index += 1;
            }
            continue;
        }
        shown.push((index + 1, lines[index]));
        index += 1;
    }
    shown
}

/// The string literals on `line`, with their escapes as written.
pub(super) fn literals(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('"') {
        if rest[..open].contains("//") {
            break;
        }
        let after = &rest[open + 1..];
        let mut end = None;
        let mut escaped = false;
        for (at, character) in after.char_indices() {
            match character {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => {
                    end = Some(at);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        found.push(&after[..end]);
        rest = &after[end + 1..];
    }
    found
}

#[test]
fn test_items_comments_attributes_and_stderr_calls_are_left_out() {
    let source = "fn shown() -> &'static str { \"Shown\" }\n\
                  #[cfg(test)]\n\
                  mod tests {\n\
                  \x20   fn hidden() { let brace = '}'; let text = \"}\"; }\n\
                  }\n\
                  // \"Comment\"\n\
                  #[doc = concat!(\n\
                  \x20   \"Attribute text\",\n\
                  \x20   \"More attribute text\"\n\
                  )]\n\
                  fn after() {\n\
                  \x20   eprintln!(\n\
                  \x20       \"Stderr here\"\n\
                  \x20   );\n\
                  \x20   label(\"Also shown\");\n\
                  }\n";
    let lines: Vec<&str> = shown_lines(source)
        .into_iter()
        .flat_map(|(_, line)| literals(line))
        .collect();
    assert_eq!(lines, ["Shown", "Also shown"]);
}
