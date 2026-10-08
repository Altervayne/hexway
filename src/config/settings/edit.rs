//! Setting a key in `settings.ini`, and the typed look edits that set one. A set
//! replaces one line or inserts one, so every other line of the file (comments,
//! blanks, unknown keys and sections, faulty records, duplicates, values the
//! resolver clamps) survives a save exactly as the person wrote it.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use super::operation::StoreOperation;
use crate::config::decode::DecodedLine;
use crate::config::ini::IniDocument;
use crate::config::look::{BarForm, BarStyle, LookPreset, SettingKey};
use crate::config::record_span::RecordHealth;

// ########
// # Edit #
// ########

/// One change the app can make, as a typed value. Its text is canonical:
/// tokens are written lowercase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Preset(LookPreset),
    Form(BarForm),
    BarStyle(BarStyle),
    /// Whether drags outside Start's edit mode do nothing.
    LockLayout(bool),
}

impl Edit {
    /// The key the edit sets.
    pub fn key(self) -> SettingKey {
        match self {
            Edit::Preset(_) => SettingKey::Preset,
            Edit::Form(_) => SettingKey::Form,
            Edit::BarStyle(_) => SettingKey::BarStyle,
            Edit::LockLayout(_) => SettingKey::StartLockLayout,
        }
    }

    /// The edit as the store operation that makes it.
    pub fn operation(self) -> StoreOperation {
        let key = self.key();
        StoreOperation::SetKey {
            section: key.section().to_owned(),
            key: key.name().to_owned(),
            value: self.value_text().to_owned(),
        }
    }

    /// The value as written to the file.
    fn value_text(self) -> &'static str {
        match self {
            Edit::Preset(preset) => preset.token(),
            Edit::Form(form) => form.token(),
            Edit::BarStyle(style) => style.token(),
            Edit::LockLayout(locked) => {
                if locked {
                    "true"
                } else {
                    "false"
                }
            }
        }
    }
}

/// Why an edit was not applied. The change is then not made at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditRefused {
    /// The section the key belongs in has a broken line, so a value written into
    /// it would never be used.
    SectionFaulted { header_line: usize },
    /// The value is blank, padded, or holds a line break or control character.
    InvalidValue,
    /// The record the key belongs to is no longer in the file.
    RecordMissing { record: String },
    /// The file was emptied outside Hexway before the change was saved.
    FileEmptied,
}

impl Display for EditRefused {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            EditRefused::SectionFaulted { header_line } => write!(
                formatter,
                "its section at line {header_line} of settings.ini has a line Hexway cannot read"
            ),
            EditRefused::InvalidValue => formatter.write_str("the value cannot be written"),
            EditRefused::RecordMissing { record } => {
                write!(formatter, "{record} is no longer in settings.ini")
            }
            EditRefused::FileEmptied => formatter.write_str(
                "settings.ini was emptied outside Hexway; the last save point that held \
                 anything is kept with the next save",
            ),
        }
    }
}

// ###########
// # Set key #
// ###########

/// The lines a fresh `settings.ini` starts from.
pub(super) const FRESH_FILE_LINES: [&str; 5] = [
    "; Hexway settings. Hexway saves changes made in the app here, and keeps your own edits and comments.",
    "; config.ini overrides anything in this file.",
    "",
    "[hexway]",
    "schema = 1",
];

/// Set `key` in `section` to `value`. The first live section of that name gets
/// it: its first entry for the key is replaced, keeping the key's spelling and
/// indentation, or a new entry follows its last entry line. With no live
/// section, one is appended at the end of the file after one blank line.
pub(super) fn set_key(
    lines: &mut Vec<DecodedLine>,
    document: &IniDocument,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), EditRefused> {
    let is_clean =
        !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control);
    if !is_clean {
        return Err(EditRefused::InvalidValue);
    }

    let live_span = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(section) && span.health != RecordHealth::Duplicate
    });
    let Some(span) = live_span else {
        if lines
            .last()
            .is_some_and(|line| !line.text.trim().is_empty())
        {
            lines.push(DecodedLine::from_text(String::new()));
        }
        lines.push(DecodedLine::from_text(format!("[{section}]")));
        lines.push(DecodedLine::from_text(format!("{key} = {value}")));
        return Ok(());
    };
    if span.health == RecordHealth::Faulted {
        return Err(EditRefused::SectionFaulted {
            header_line: span.header_line,
        });
    }

    let existing = document
        .section(section)
        .and_then(|intact| intact.entry(key));
    match existing {
        Some(entry) => {
            let index = entry.line_number - 1;
            let text = &lines[index].text;
            let indent = &text[..text.len() - text.trim_start().len()];
            let replaced = format!("{indent}{} = {value}", entry.key);
            lines[index] = DecodedLine::from_text(replaced);
        }
        None => {
            // Comments and blanks after the last entry stay below the new one: they
            // belong to whatever follows.
            let insert_at = span.last_entry_line.unwrap_or(span.header_line);
            lines.insert(
                insert_at,
                DecodedLine::from_text(format!("{key} = {value}")),
            );
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditRefused, set_key};
    use crate::config::decode::{DecodedLine, decode};
    use crate::config::ini::parse;

    /// Set a key in `text` and return the resulting lines.
    fn edited(
        text: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<Vec<String>, EditRefused> {
        let decoded = decode(text.as_bytes()).expect("the fixture decodes");
        let document = parse(&decoded, &mut Vec::new());
        let mut lines: Vec<DecodedLine> = decoded.lines;
        set_key(&mut lines, &document, section, key, value)?;
        Ok(lines.into_iter().map(|line| line.text).collect())
    }

    #[test]
    fn a_replace_keeps_the_spelling_and_indentation_and_changes_one_line() {
        let lines = edited(
            "; mine\n[Look]\n  FORM = docked\nwidth = slim\n",
            "look",
            "form",
            "islands",
        )
        .unwrap();
        assert_eq!(
            lines,
            ["; mine", "[Look]", "  FORM = islands", "width = slim"]
        );
    }

    #[test]
    fn an_insert_lands_after_the_last_entry_and_before_trailing_comments() {
        let lines = edited(
            "[look]\nform = docked\n; next up\n\n[colors]\n",
            "look",
            "preset",
            "bridge",
        )
        .unwrap();
        assert_eq!(
            lines,
            [
                "[look]",
                "form = docked",
                "preset = bridge",
                "; next up",
                "",
                "[colors]"
            ]
        );
        let empty_section = edited("[look]\n; nothing yet\n", "look", "form", "islands").unwrap();
        assert_eq!(empty_section, ["[look]", "form = islands", "; nothing yet"]);
    }

    #[test]
    fn a_missing_section_is_appended_after_one_blank_line() {
        let lines = edited("[hexway]\nschema = 1\n", "look", "form", "islands").unwrap();
        assert_eq!(
            lines,
            ["[hexway]", "schema = 1", "", "[look]", "form = islands"]
        );
        let after_blank = edited("[hexway]\n\n", "look", "form", "islands").unwrap();
        assert_eq!(after_blank, ["[hexway]", "", "[look]", "form = islands"]);
        let from_nothing = edited("", "look", "form", "islands").unwrap();
        assert_eq!(from_nothing, ["[look]", "form = islands"]);
    }

    #[test]
    fn the_first_of_duplicate_sections_and_keys_is_the_target() {
        let lines = edited(
            "[look]\nform = docked\nform = islands\n[look]\nform = docked\n",
            "look",
            "form",
            "islands",
        )
        .unwrap();
        assert_eq!(
            lines,
            [
                "[look]",
                "form = islands",
                "form = islands",
                "[look]",
                "form = docked"
            ]
        );
    }

    #[test]
    fn a_faulted_section_is_refused() {
        assert_eq!(
            edited("[look]\nnonsense\n", "look", "form", "islands"),
            Err(EditRefused::SectionFaulted { header_line: 1 })
        );
    }

    #[test]
    fn invalid_values_are_refused() {
        for value in ["", " islands", "islands ", "is\nlands", "is\tlands"] {
            assert_eq!(
                edited("[look]\n", "look", "form", value),
                Err(EditRefused::InvalidValue),
                "{value:?}"
            );
        }
    }

    /// Whether every line of `before` appears in `after`, in order.
    fn is_subsequence(before: &[&str], after: &[String]) -> bool {
        let mut remaining = after.iter();
        before
            .iter()
            .all(|line| remaining.any(|candidate| candidate == line))
    }

    #[test]
    fn every_untouched_line_is_identical_after_an_accepted_edit() {
        let fixture = "; head\nstray = 1\n[look]\nform = docked\nthickness = 300\n\n[x]\ny = 2\n\
                       [colors]\nbroken line\n[look]\nform = islands\n# tail\n";
        let before: Vec<&str> = fixture.lines().collect();
        for (section, key) in [("look", "form"), ("look", "preset"), ("hexway", "schema")] {
            let after = edited(fixture, section, key, "value").unwrap();
            let one_line_replaced = after.len() == before.len()
                && before
                    .iter()
                    .zip(&after)
                    .filter(|(old, new)| **old != new.as_str())
                    .count()
                    == 1;
            let only_lines_added =
                after.len() <= before.len() + 3 && is_subsequence(&before, &after);
            assert!(
                one_line_replaced || only_lines_added,
                "{section} {key}: {after:?}"
            );
        }
    }
}
