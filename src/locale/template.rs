//! One catalog value, read once into literal pieces and named placeholders.
//! `{name}` is a placeholder, `{{` and `}}` are the only escapes, and any other
//! brace is a fault. A value with no placeholder keeps its whole text, so a
//! static label is handed out without building anything.

/// Why a value's braces do not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BraceFault {
    /// A `{` with no `}` before the end, or a lone `}`.
    Stray,
    /// `{}`, or a name outside `[a-z_]`.
    BadName,
}

/// One piece of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    Literal(String),
    Slot(&'static str),
}

/// A value read into pieces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pieces: Vec<Piece>,
    /// The whole text when there is no placeholder.
    plain: Option<String>,
}

impl Template {
    pub fn parse(value: &'static str) -> Result<Template, BraceFault> {
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut rest = value;
        while let Some(index) = rest.find(['{', '}']) {
            literal.push_str(&rest[..index]);
            let brace = &rest[index..];
            if let Some(after) = brace.strip_prefix("{{") {
                literal.push('{');
                rest = after;
            } else if let Some(after) = brace.strip_prefix("}}") {
                literal.push('}');
                rest = after;
            } else if brace.starts_with('}') {
                return Err(BraceFault::Stray);
            } else {
                let after = &brace[1..];
                let close = after.find('}').ok_or(BraceFault::Stray)?;
                let name = &after[..close];
                if name.contains('{') {
                    return Err(BraceFault::Stray);
                }
                if !is_placeholder_name(name) {
                    return Err(BraceFault::BadName);
                }
                if !literal.is_empty() {
                    pieces.push(Piece::Literal(std::mem::take(&mut literal)));
                }
                pieces.push(Piece::Slot(name));
                rest = &after[close + 1..];
            }
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            pieces.push(Piece::Literal(literal));
        }
        Ok(Template::from_pieces(pieces))
    }

    pub(super) fn from_pieces(pieces: Vec<Piece>) -> Template {
        let plain = pieces
            .iter()
            .all(|piece| matches!(piece, Piece::Literal(_)))
            .then(|| {
                pieces
                    .iter()
                    .map(|piece| match piece {
                        Piece::Literal(text) => text.as_str(),
                        Piece::Slot(_) => "",
                    })
                    .collect()
            });
        Template { pieces, plain }
    }

    pub(super) fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The text of a value with no placeholder.
    pub fn plain(&self) -> Option<&str> {
        self.plain.as_deref()
    }

    /// Every placeholder name, sorted, each once.
    pub fn placeholders(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Slot(name) => Some(*name),
                Piece::Literal(_) => None,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The text with each placeholder's value; a placeholder with no value
    /// stays as written.
    pub fn render<'value>(&self, value_of: impl Fn(&str) -> Option<&'value str>) -> String {
        if let Some(plain) = &self.plain {
            return plain.clone();
        }
        let mut text = String::new();
        for piece in &self.pieces {
            match piece {
                Piece::Literal(literal) => text.push_str(literal),
                Piece::Slot(name) => match value_of(name) {
                    Some(value) => text.push_str(value),
                    None => {
                        text.push('{');
                        text.push_str(name);
                        text.push('}');
                    }
                },
            }
        }
        text
    }

    /// French spacing, in the literal pieces only: a space directly before
    /// `:`, `;`, `!` or `?`, directly after `{count}`, or between a number (a
    /// digit or a placeholder) and its unit, becomes a no-break space, so a
    /// wrap never strands the mark or splits a number from its unit. A filled
    /// value is never touched.
    pub(super) fn with_french_spacing(&self) -> Template {
        let (mut after_count, mut after_slot) = (false, false);
        let pieces = self
            .pieces
            .iter()
            .map(|piece| match piece {
                Piece::Slot(name) => {
                    after_count = *name == "count";
                    after_slot = NUMBERS.contains(name);
                    Piece::Slot(name)
                }
                Piece::Literal(literal) => {
                    let mut spaced = String::with_capacity(literal.len() + 4);
                    let characters: Vec<char> = literal.chars().collect();
                    for (index, character) in characters.iter().enumerate() {
                        let before_mark = characters
                            .get(index + 1)
                            .is_some_and(|next| matches!(next, ':' | ';' | '!' | '?'));
                        let leads_after_count = index == 0 && after_count;
                        let after_number = match index {
                            0 => after_slot,
                            _ => characters[index - 1].is_ascii_digit(),
                        };
                        let unit_after_number =
                            after_number && unit_follows(&characters[index + 1..]);
                        if *character == ' '
                            && (before_mark || leads_after_count || unit_after_number)
                        {
                            spaced.push('\u{a0}');
                        } else {
                            spaced.push(*character);
                        }
                    }
                    (after_count, after_slot) = (false, false);
                    Piece::Literal(spaced)
                }
            })
            .collect();
        Template::from_pieces(pieces)
    }
}

/// The placeholders that hold a number a unit may follow.
const NUMBERS: [&str; 11] = [
    "count", "value", "number", "scale", "hours", "minutes", "seconds", "width", "height", "size", "total",
];
/// The units a number keeps beside it: hours, minutes, seconds, sizes,
/// percent, pixels.
pub(super) const UNITS: [&str; 13] = [
    "h", "min", "s", "ms", "K", "M", "G", "Ko", "Mo", "Go", "%", "px", "DIP",
];

/// Whether `rest` starts with a unit, as a word of its own.
fn unit_follows(rest: &[char]) -> bool {
    let word: String = rest
        .iter()
        .take_while(|character| character.is_alphanumeric() || **character == '%')
        .collect();
    let boundary = rest
        .get(word.chars().count())
        .is_none_or(|next| !matches!(next, '\'' | '\u{2019}'));
    boundary && UNITS.contains(&word.as_str())
}

/// `[a-z_]+`.
pub fn is_placeholder_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BraceFault, Template};

    fn rendered(value: &'static str, values: &[(&str, &str)]) -> String {
        Template::parse(value)
            .expect("a value that reads")
            .render(|name| {
                values
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| *value)
            })
    }

    #[test]
    fn each_placeholder_takes_its_named_value_wherever_it_stands() {
        let values = [("chord", "Ctrl+K"), ("hive", "Work")];
        assert_eq!(
            rendered("{chord} already brings {hive} forward.", &values),
            "Ctrl+K already brings Work forward."
        );
        assert_eq!(rendered("{hive}: {chord}", &values), "Work: Ctrl+K");
        assert_eq!(rendered("{missing} stays", &values), "{missing} stays");
    }

    #[test]
    fn doubled_braces_are_literal_braces_and_stray_ones_are_faults() {
        assert_eq!(
            rendered("{{name}} is {name}", &[("name", "x")]),
            "{name} is x"
        );
        assert_eq!(Template::parse("a { b"), Err(BraceFault::Stray));
        assert_eq!(Template::parse("a } b"), Err(BraceFault::Stray));
        assert_eq!(Template::parse("a {} b"), Err(BraceFault::BadName));
        assert_eq!(Template::parse("a {Name} b"), Err(BraceFault::BadName));
        assert_eq!(Template::parse("{a{b}"), Err(BraceFault::Stray));
    }

    #[test]
    fn a_value_with_no_placeholder_keeps_its_whole_text() {
        let template = Template::parse("Close window").expect("reads");
        assert_eq!(template.plain(), Some("Close window"));
        assert!(
            Template::parse("{count} windows")
                .expect("reads")
                .plain()
                .is_none()
        );
    }

    #[test]
    fn french_spacing_binds_marks_and_counts_in_literal_pieces_only() {
        let template = Template::parse("Lancer {name} ? {count} s : fin")
            .expect("reads")
            .with_french_spacing();
        let text = template.render(|name| Some(if name == "count" { "15" } else { "a ? b" }));
        assert_eq!(text, "Lancer a ? b\u{a0}? 15\u{a0}s\u{a0}: fin");
        let duration = Template::parse("{hours} h {minutes} min, {scale} %")
            .expect("reads")
            .with_french_spacing()
            .render(|name| Some(if name == "scale" { "150" } else { "3" }));
        assert_eq!(duration, "3\u{a0}h 3\u{a0}min, 150\u{a0}%");
    }

    #[test]
    fn a_unit_binds_to_a_number_and_never_to_a_name() {
        let spaced = |value: &'static str| {
            Template::parse(value)
                .expect("reads")
                .with_french_spacing()
                .render(|_| None)
        };
        assert_eq!(spaced("{value} s"), "{value}\u{a0}s");
        assert_eq!(spaced("moins de 20 Mo"), "moins de 20\u{a0}Mo");
        assert_eq!(spaced("{value} %"), "{value}\u{a0}%");
        assert_eq!(spaced("{step} s'est ferm\u{e9}"), "{step} s'est ferm\u{e9}");
        assert_eq!(spaced("{name} s"), "{name} s");
        assert_eq!(spaced("20 s\u{2019}ouvre"), "20 s\u{2019}ouvre");
        assert_eq!(spaced("20 secondes"), "20 secondes");
    }
}
