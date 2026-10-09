//! The word breaker every wrapped line in `ui` goes through: the text core
//! never wraps, so a line is broken here, with the measuring injected. A
//! no-break space holds: a word cut because it is too wide is never cut
//! beside one, so a French mark or unit never starts a line.

/// `text` broken into lines no wider than `width`: at spaces where it can,
/// inside a word where a word alone is too wide, so nothing is cut off.
pub(in crate::ui) fn wrap(measure: &dyn Fn(&str) -> f32, text: &str, width: f32) -> Vec<String> {
    let fits = |line: &str| measure(line) <= width;
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if fits(&candidate) {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        for character in word.chars() {
            current.push(character);
            let glued = character == '\u{a0}';
            let after_glue = current.chars().rev().nth(1) == Some('\u{a0}');
            if !fits(&current) && current.chars().count() > 1 && !glued && !after_glue {
                current.pop();
                lines.push(std::mem::take(&mut current));
                current.push(character);
            }
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}
