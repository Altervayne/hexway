//! The loader's problem reports. The decoder, reader, and mapping push a
//! `Diagnostic` per problem instead of printing, and only `load` prints them,
//! sorted by line and capped. Every message names the line, what is wrong, and
//! what Hexway did instead. Names, keys, and values echoed back are the person's
//! own spelling, cut short so one runaway line cannot flood stderr.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use super::decode::{TextEncoding, UndecodableFile};

// ##############
// # Diagnostic #
// ##############

// The longest name, key, or value echoed into a message, in characters.
const MAXIMUM_ECHOED_CHARACTERS: usize = 40;

// At most this many line-level problems are printed; a file that is not a config
// at all faults on every line, and this many are enough to recognise it.
const MAXIMUM_PRINTED_DIAGNOSTICS: usize = 20;

/// One problem on one line of the file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Diagnostic {
    pub(super) line_number: usize,
    pub(super) kind: DiagnosticKind,
}

impl Diagnostic {
    pub(super) fn new(line_number: usize, kind: DiagnosticKind) -> Diagnostic {
        Diagnostic { line_number, kind }
    }
}

/// What a faulty line costs: the part of the file that is ignored because of it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Consequence {
    /// A line outside any section: only the line itself.
    Line,
    /// The section the line sits in, named with its header line.
    EnclosingSection { name: String, line_number: usize },
    /// The line is a header: the section it opens.
    OpenedSection,
}

/// Every problem the loader reports.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum DiagnosticKind {
    // Reader.
    UndecodableLine {
        encoding: TextEncoding,
        consequence: Consequence,
    },
    UnterminatedSectionHeader,
    TextAfterSectionHeader,
    EmptySectionName,
    DuplicateSection {
        name: String,
        first_line_number: usize,
    },
    MissingAssignment {
        consequence: Consequence,
    },
    MissingKey {
        consequence: Consequence,
    },
    EntryOutsideSection {
        key: String,
    },
    DuplicateKey {
        section: String,
        key: String,
        first_line_number: usize,
    },
    // Mapping.
    UnknownSection {
        name: String,
    },
    UnknownKey {
        section: String,
        key: String,
    },
    LauncherWithoutTarget {
        section: String,
    },
    InvalidValue {
        section: String,
        key: String,
        value: String,
        expected: &'static str,
        used: String,
    },
    ValueOutOfRange {
        section: String,
        key: String,
        value: String,
        minimum: String,
        maximum: String,
        used: String,
    },
}

/// The lines `load` prints: sorted by line number (stable, so problems on one
/// line keep the order they were found in), capped, and prefixed with the file
/// name.
pub(super) fn report_lines(file_name: &str, mut diagnostics: Vec<Diagnostic>) -> Vec<String> {
    diagnostics.sort_by_key(|diagnostic| diagnostic.line_number);
    let mut lines: Vec<String> = diagnostics
        .iter()
        .take(MAXIMUM_PRINTED_DIAGNOSTICS)
        .map(|diagnostic| format!("hexway: {file_name} {diagnostic}"))
        .collect();
    let hidden_count = diagnostics
        .len()
        .saturating_sub(MAXIMUM_PRINTED_DIAGNOSTICS);
    if hidden_count > 0 {
        let noun = if hidden_count == 1 {
            "problem"
        } else {
            "problems"
        };
        lines.push(format!(
            "hexway: {file_name}: {hidden_count} more {noun} not shown"
        ));
    }
    lines
}

// ############
// # Messages #
// ############

/// Text echoed from the file, cut to `MAXIMUM_ECHOED_CHARACTERS` on a char
/// boundary with `...` appended when longer.
struct Echoed<'a>(&'a str);

impl Display for Echoed<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.0.char_indices().nth(MAXIMUM_ECHOED_CHARACTERS) {
            Some((cut_index, _)) => write!(formatter, "{}...", &self.0[..cut_index]),
            None => formatter.write_str(self.0),
        }
    }
}

impl Display for Consequence {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Consequence::Line => formatter.write_str("line ignored"),
            Consequence::EnclosingSection { name, line_number } => {
                write!(
                    formatter,
                    "section [{}] (line {line_number}) ignored",
                    Echoed(name)
                )
            }
            Consequence::OpenedSection => formatter.write_str("this section is ignored"),
        }
    }
}

impl Display for Diagnostic {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: ", self.line_number)?;
        match &self.kind {
            DiagnosticKind::UndecodableLine {
                encoding,
                consequence,
            } => {
                let problem = match encoding {
                    TextEncoding::Utf8 => "not valid UTF-8 (save the file as UTF-8)",
                    TextEncoding::Utf16LittleEndian | TextEncoding::Utf16BigEndian => {
                        "not valid UTF-16"
                    }
                };
                write!(formatter, "{problem}; {consequence}")
            }
            DiagnosticKind::UnterminatedSectionHeader => formatter.write_str(
                "section header has no closing ']'; it and its lines are ignored up to the next header",
            ),
            DiagnosticKind::TextAfterSectionHeader => formatter.write_str(
                "text after the closing ']' (only a '#' or ';' comment may follow it); this section is ignored",
            ),
            DiagnosticKind::EmptySectionName => {
                formatter.write_str("empty section name; this section is ignored")
            }
            DiagnosticKind::DuplicateSection {
                name,
                first_line_number,
            } => write!(
                formatter,
                "[{}] already appears at line {first_line_number}; this copy is ignored",
                Echoed(name)
            ),
            DiagnosticKind::MissingAssignment { consequence } => write!(
                formatter,
                "expected 'key = value', a [section] header, or a comment; {consequence}"
            ),
            DiagnosticKind::MissingKey { consequence } => {
                write!(formatter, "'=' with no key before it; {consequence}")
            }
            DiagnosticKind::EntryOutsideSection { key } => write!(
                formatter,
                "'{}' is not under any [section]; ignored",
                Echoed(key)
            ),
            DiagnosticKind::DuplicateKey {
                section,
                key,
                first_line_number,
            } => write!(
                formatter,
                "'{}' is already set at line {first_line_number} in [{}]; this one is ignored",
                Echoed(key),
                Echoed(section)
            ),
            DiagnosticKind::UnknownSection { name } => write!(
                formatter,
                "unknown section [{}] (expected bar, monitoring, launcher.<name>, or a monitor \
                 such as \\\\.\\DISPLAY1); ignored",
                Echoed(name)
            ),
            DiagnosticKind::UnknownKey { section, key } => write!(
                formatter,
                "[{}] has no setting '{}'; ignored",
                Echoed(section),
                Echoed(key)
            ),
            DiagnosticKind::LauncherWithoutTarget { section } => write!(
                formatter,
                "[{}] has no target; not shown in the hub",
                Echoed(section)
            ),
            DiagnosticKind::InvalidValue {
                section,
                key,
                value,
                expected,
                used,
            } => write!(
                formatter,
                "[{}] {} '{}' is not {expected}; using {used}",
                Echoed(section),
                Echoed(key),
                Echoed(value)
            ),
            DiagnosticKind::ValueOutOfRange {
                section,
                key,
                value,
                minimum,
                maximum,
                used,
            } => write!(
                formatter,
                "[{}] {} {} is outside {minimum}-{maximum}; using {used}",
                Echoed(section),
                Echoed(key),
                Echoed(value)
            ),
        }
    }
}

impl Display for UndecodableFile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            UndecodableFile::Utf32 => {
                formatter.write_str("is UTF-32, which Hexway does not read; save it as UTF-8")
            }
            UndecodableFile::ContainsNul => formatter.write_str(
                "contains NUL bytes (UTF-16 without a byte-order mark, or not a text file); \
                 save it as UTF-8",
            ),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        Consequence, Diagnostic, DiagnosticKind, MAXIMUM_PRINTED_DIAGNOSTICS, TextEncoding,
        UndecodableFile, report_lines,
    };

    fn section_ignored(name: &str, line_number: usize) -> Consequence {
        Consequence::EnclosingSection {
            name: name.to_owned(),
            line_number,
        }
    }

    #[test]
    fn every_kind_renders_its_message() {
        let cases = [
            (
                Diagnostic::new(
                    8,
                    DiagnosticKind::UndecodableLine {
                        encoding: TextEncoding::Utf8,
                        consequence: section_ignored("launcher.A", 7),
                    },
                ),
                "line 8: not valid UTF-8 (save the file as UTF-8); section [launcher.A] (line 7) ignored",
            ),
            (
                Diagnostic::new(
                    8,
                    DiagnosticKind::UndecodableLine {
                        encoding: TextEncoding::Utf16BigEndian,
                        consequence: section_ignored("launcher.A", 7),
                    },
                ),
                "line 8: not valid UTF-16; section [launcher.A] (line 7) ignored",
            ),
            (
                Diagnostic::new(
                    7,
                    DiagnosticKind::UndecodableLine {
                        encoding: TextEncoding::Utf8,
                        consequence: Consequence::OpenedSection,
                    },
                ),
                "line 7: not valid UTF-8 (save the file as UTF-8); this section is ignored",
            ),
            (
                Diagnostic::new(3, DiagnosticKind::UnterminatedSectionHeader),
                "line 3: section header has no closing ']'; it and its lines are ignored up to the next header",
            ),
            (
                Diagnostic::new(3, DiagnosticKind::TextAfterSectionHeader),
                "line 3: text after the closing ']' (only a '#' or ';' comment may follow it); this section is ignored",
            ),
            (
                Diagnostic::new(3, DiagnosticKind::EmptySectionName),
                "line 3: empty section name; this section is ignored",
            ),
            (
                Diagnostic::new(
                    20,
                    DiagnosticKind::DuplicateSection {
                        name: "bar".to_owned(),
                        first_line_number: 3,
                    },
                ),
                "line 20: [bar] already appears at line 3; this copy is ignored",
            ),
            (
                Diagnostic::new(
                    9,
                    DiagnosticKind::MissingAssignment {
                        consequence: section_ignored("bar", 7),
                    },
                ),
                "line 9: expected 'key = value', a [section] header, or a comment; section [bar] (line 7) ignored",
            ),
            (
                Diagnostic::new(
                    1,
                    DiagnosticKind::MissingAssignment {
                        consequence: Consequence::Line,
                    },
                ),
                "line 1: expected 'key = value', a [section] header, or a comment; line ignored",
            ),
            (
                Diagnostic::new(
                    9,
                    DiagnosticKind::MissingKey {
                        consequence: section_ignored("bar", 7),
                    },
                ),
                "line 9: '=' with no key before it; section [bar] (line 7) ignored",
            ),
            (
                Diagnostic::new(
                    1,
                    DiagnosticKind::EntryOutsideSection {
                        key: "thickness_logical_pixels".to_owned(),
                    },
                ),
                "line 1: 'thickness_logical_pixels' is not under any [section]; ignored",
            ),
            (
                Diagnostic::new(
                    9,
                    DiagnosticKind::DuplicateKey {
                        section: "\\\\.\\DISPLAY1".to_owned(),
                        key: "edge".to_owned(),
                        first_line_number: 8,
                    },
                ),
                "line 9: 'edge' is already set at line 8 in [\\\\.\\DISPLAY1]; this one is ignored",
            ),
            (
                Diagnostic::new(
                    12,
                    DiagnosticKind::UnknownSection {
                        name: "bra".to_owned(),
                    },
                ),
                "line 12: unknown section [bra] (expected bar, monitoring, launcher.<name>, or a monitor such as \\\\.\\DISPLAY1); ignored",
            ),
            (
                Diagnostic::new(
                    13,
                    DiagnosticKind::UnknownKey {
                        section: "bar".to_owned(),
                        key: "thicknes".to_owned(),
                    },
                ),
                "line 13: [bar] has no setting 'thicknes'; ignored",
            ),
            (
                Diagnostic::new(
                    15,
                    DiagnosticKind::LauncherWithoutTarget {
                        section: "launcher.Tool".to_owned(),
                    },
                ),
                "line 15: [launcher.Tool] has no target; not shown in the hub",
            ),
            (
                Diagnostic::new(
                    13,
                    DiagnosticKind::InvalidValue {
                        section: "bar".to_owned(),
                        key: "thickness_logical_pixels".to_owned(),
                        value: "banana".to_owned(),
                        expected: "a number",
                        used: "48".to_owned(),
                    },
                ),
                "line 13: [bar] thickness_logical_pixels 'banana' is not a number; using 48",
            ),
            (
                Diagnostic::new(
                    13,
                    DiagnosticKind::ValueOutOfRange {
                        section: "bar".to_owned(),
                        key: "thickness_logical_pixels".to_owned(),
                        value: "300".to_owned(),
                        minimum: "16".to_owned(),
                        maximum: "256".to_owned(),
                        used: "256".to_owned(),
                    },
                ),
                "line 13: [bar] thickness_logical_pixels 300 is outside 16-256; using 256",
            ),
        ];
        for (diagnostic, expected) in cases {
            assert_eq!(diagnostic.to_string(), expected);
        }
    }

    #[test]
    fn undecodable_messages_never_say_could_not_read() {
        for undecodable in [UndecodableFile::Utf32, UndecodableFile::ContainsNul] {
            let message = undecodable.to_string();
            assert!(!message.contains("could not read"), "{message}");
            assert!(message.contains("save it as UTF-8"), "{message}");
        }
    }

    #[test]
    fn long_echoed_text_is_cut_on_a_char_boundary() {
        let long_key = "\u{E9}".repeat(50);
        let diagnostic = Diagnostic::new(1, DiagnosticKind::EntryOutsideSection { key: long_key });
        let expected = format!(
            "line 1: '{}...' is not under any [section]; ignored",
            "\u{E9}".repeat(40)
        );
        assert_eq!(diagnostic.to_string(), expected);
    }

    #[test]
    fn report_is_sorted_by_line_and_capped() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS + 5)
            .rev()
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS + 1);
        assert_eq!(
            lines[0],
            "hexway: config.ini line 1: empty section name; this section is ignored"
        );
        assert_eq!(
            lines[MAXIMUM_PRINTED_DIAGNOSTICS],
            "hexway: config.ini: 5 more problems not shown"
        );
    }

    #[test]
    fn one_hidden_problem_is_singular() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS + 1)
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS + 1);
        assert_eq!(
            lines[MAXIMUM_PRINTED_DIAGNOSTICS],
            "hexway: config.ini: 1 more problem not shown"
        );
    }

    #[test]
    fn report_at_the_cap_hides_nothing() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS)
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS);
        assert!(lines.iter().all(|line| !line.contains("not shown")));
    }
}
