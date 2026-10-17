//! The text of every loader problem. A message names the line, what is wrong,
//! and what Hexway did instead, worded for the file it was found in: a section
//! `config.ini` drops is ignored, while one `settings.ini` cannot use is still
//! kept in the file, because Hexway saves that file and never throws a line
//! away. Names, keys, and values echoed back are the person's own spelling, cut
//! short so one runaway line cannot flood stderr.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use super::decode::{TextEncoding, UndecodableFile};
use super::diagnostic::{AccentRefusal, Consequence, Diagnostic, DiagnosticKind, FilePolicy};
use super::records::{RecordPart, record_class_of};

// The longest name, key, or value echoed into a message, in characters.
const MAXIMUM_ECHOED_CHARACTERS: usize = 40;

// ############
// # Messages #
// ############

/// What the records of a misplaced section's part are called.
fn record_part_noun(name: &str) -> &'static str {
    match record_class_of(name).map(|class| class.part()) {
        Some(RecordPart::Bar) => "bar pins",
        Some(RecordPart::Screens) => "screens",
        Some(RecordPart::Hives) => "hives",
        Some(RecordPart::Look) => "presets",
        Some(RecordPart::Start) | None => "Start tiles",
    }
}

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

impl FilePolicy {
    /// What happens to a part of the file Hexway does not use.
    fn unused(self) -> &'static str {
        match self {
            FilePolicy::ConfigFile => "ignored",
            FilePolicy::SettingsFile => "not used (kept in the file)",
        }
    }
}

/// A consequence worded for its file.
struct ConsequenceText<'a>(&'a Consequence, FilePolicy);

impl Display for ConsequenceText<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let unused = self.1.unused();
        match self.0 {
            Consequence::Line => write!(formatter, "line {unused}"),
            Consequence::EnclosingSection { name, line_number } => write!(
                formatter,
                "section [{}] (line {line_number}) {unused}",
                Echoed(name)
            ),
            Consequence::OpenedSection => write!(formatter, "this section is {unused}"),
        }
    }
}

impl Display for AccentRefusal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            AccentRefusal::TooDark => "is too dark to read on the bar",
            AccentRefusal::NoReadableText => "leaves no readable text colour on top of it",
            AccentRefusal::TooCloseToAlert => "is too close to the alert red",
        })
    }
}

/// A diagnostic worded for its file.
pub(super) struct DiagnosticText<'a>(pub(super) &'a Diagnostic, pub(super) FilePolicy);

impl Display for DiagnosticText<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let DiagnosticText(diagnostic, policy) = *self;
        let unused = policy.unused();
        write!(formatter, "line {}: ", diagnostic.line_number)?;
        match &diagnostic.kind {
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
                write!(
                    formatter,
                    "{problem}; {}",
                    ConsequenceText(consequence, policy)
                )
            }
            DiagnosticKind::UnterminatedSectionHeader => write!(
                formatter,
                "section header has no closing ']'; it and its lines are {unused} up to the next header"
            ),
            DiagnosticKind::TextAfterSectionHeader => write!(
                formatter,
                "text after the closing ']' (only a '#' or ';' comment may follow it); this section is {unused}"
            ),
            DiagnosticKind::EmptySectionName => {
                write!(formatter, "empty section name; this section is {unused}")
            }
            DiagnosticKind::DuplicateSection {
                name,
                first_line_number,
            } => write!(
                formatter,
                "[{}] already appears at line {first_line_number}; this copy is {unused}",
                Echoed(name)
            ),
            DiagnosticKind::MissingAssignment { consequence } => write!(
                formatter,
                "expected 'key = value', a [section] header, or a comment; {}",
                ConsequenceText(consequence, policy)
            ),
            DiagnosticKind::MissingKey { consequence } => write!(
                formatter,
                "'=' with no key before it; {}",
                ConsequenceText(consequence, policy)
            ),
            DiagnosticKind::EntryOutsideSection { key } => write!(
                formatter,
                "'{}' is not under any [section]; {unused}",
                Echoed(key)
            ),
            DiagnosticKind::DuplicateKey {
                section,
                key,
                first_line_number,
            } => write!(
                formatter,
                "'{}' is already set at line {first_line_number} in [{}]; this one is {unused}",
                Echoed(key),
                Echoed(section)
            ),
            DiagnosticKind::UnknownSection { name } => match policy {
                FilePolicy::ConfigFile => write!(
                    formatter,
                    "unknown section [{}] (expected look, colors, monitoring, start, \
                     launcher.<name>, or a monitor such as \\\\.\\DISPLAY1); ignored",
                    Echoed(name)
                ),
                FilePolicy::SettingsFile => write!(
                    formatter,
                    "unknown section [{}]; kept in the file, not used",
                    Echoed(name)
                ),
            },
            DiagnosticKind::RecordInConfigFile { name } => write!(
                formatter,
                "unknown section [{}] ({} live in settings.ini); ignored",
                Echoed(name),
                record_part_noun(name)
            ),
            DiagnosticKind::StartRecord { record, problem } => {
                write!(formatter, "{}: {problem}", Echoed(record))
            }
            DiagnosticKind::RetiredBarSection { name } => write!(
                formatter,
                "[{}] moved: the bar's thickness is now [look] thickness; {unused}",
                Echoed(name)
            ),
            DiagnosticKind::UnknownKey { section, key } => {
                let fate = match policy {
                    FilePolicy::ConfigFile => "ignored",
                    FilePolicy::SettingsFile => "kept in the file, not used",
                };
                write!(
                    formatter,
                    "[{}] has no setting '{}'; {fate}",
                    Echoed(section),
                    Echoed(key)
                )
            }
            DiagnosticKind::UnknownToken {
                section,
                key,
                token,
            } => write!(
                formatter,
                "[{}] {} '{}' is not a known detail; {unused}",
                Echoed(section),
                Echoed(key),
                Echoed(token)
            ),
            DiagnosticKind::UnknownModule { section, key, token } => {
                let (section, key, token) = (Echoed(section), Echoed(key), Echoed(token));
                let known = "is not a module this build knows";
                write!(formatter, "[{section}] {key} '{token}' {known}; {unused}")
            }
            DiagnosticKind::RepeatedModule { section, key, token } => {
                let (section, key, token) = (Echoed(section), Echoed(key), Echoed(token));
                let first = "again; its first place is used and this one is";
                write!(formatter, "[{section}] {key} lists '{token}' {first} {unused}")
            }
            DiagnosticKind::LauncherWithoutTarget { section } => write!(
                formatter,
                "[{}] has no target; not shown in Start",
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
            DiagnosticKind::AccentRefused {
                section,
                key,
                value,
                reason,
                used,
            } => write!(
                formatter,
                "[{}] {} '{}' {reason}; using {used}",
                Echoed(section),
                Echoed(key),
                Echoed(value)
            ),
            DiagnosticKind::UnusablePrivateValue { section, key, expected, used } => write!(formatter, "[{}] {} is not {expected}; {used}", Echoed(section), Echoed(key)),
            DiagnosticKind::SeedClamped {
                section,
                key,
                value,
                used,
            } => write!(
                formatter,
                "[{}] {} '{}' is outside the range that keeps text readable; drawn as {used}",
                Echoed(section),
                Echoed(key),
                Echoed(value)
            ),
        }
    }
}

impl Display for Diagnostic {
    /// The `config.ini` wording.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        DiagnosticText(self, FilePolicy::ConfigFile).fmt(formatter)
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
    use super::super::decode::{TextEncoding, UndecodableFile};
    use super::super::diagnostic::{
        AccentRefusal, Consequence, Diagnostic, DiagnosticKind, FilePolicy,
    };
    use super::DiagnosticText;

    fn section_ignored(name: &str, line_number: usize) -> Consequence {
        Consequence::EnclosingSection {
            name: name.to_owned(),
            line_number,
        }
    }

    fn settings_text(diagnostic: &Diagnostic) -> String {
        DiagnosticText(diagnostic, FilePolicy::SettingsFile).to_string()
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
                "line 12: unknown section [bra] (expected look, colors, monitoring, start, launcher.<name>, or a monitor such as \\\\.\\DISPLAY1); ignored",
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
                "line 15: [launcher.Tool] has no target; not shown in Start",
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
    fn settings_file_wording_keeps_what_it_does_not_use() {
        let cases = [
            (
                Diagnostic::new(
                    9,
                    DiagnosticKind::MissingAssignment {
                        consequence: section_ignored("look", 7),
                    },
                ),
                "line 9: expected 'key = value', a [section] header, or a comment; section [look] \
                 (line 7) not used (kept in the file)",
            ),
            (
                Diagnostic::new(
                    5,
                    DiagnosticKind::DuplicateSection {
                        name: "look".to_owned(),
                        first_line_number: 3,
                    },
                ),
                "line 5: [look] already appears at line 3; this copy is not used (kept in the file)",
            ),
            (
                Diagnostic::new(
                    9,
                    DiagnosticKind::DuplicateKey {
                        section: "look".to_owned(),
                        key: "form".to_owned(),
                        first_line_number: 8,
                    },
                ),
                "line 9: 'form' is already set at line 8 in [look]; this one is not used (kept in \
                 the file)",
            ),
            (
                Diagnostic::new(
                    2,
                    DiagnosticKind::UnknownSection {
                        name: "x".to_owned(),
                    },
                ),
                "line 2: unknown section [x]; kept in the file, not used",
            ),
            (
                Diagnostic::new(
                    4,
                    DiagnosticKind::UnknownKey {
                        section: "look".to_owned(),
                        key: "x".to_owned(),
                    },
                ),
                "line 4: [look] has no setting 'x'; kept in the file, not used",
            ),
        ];
        for (diagnostic, expected) in cases {
            assert_eq!(settings_text(&diagnostic), expected);
        }
    }

    #[test]
    fn the_new_kinds_render_their_messages() {
        let unknown_token = Diagnostic::new(
            9,
            DiagnosticKind::UnknownToken {
                section: "look".to_owned(),
                key: "details".to_owned(),
                token: "hexagons".to_owned(),
            },
        );
        assert_eq!(
            unknown_token.to_string(),
            "line 9: [look] details 'hexagons' is not a known detail; ignored"
        );
        let refused = Diagnostic::new(
            4,
            DiagnosticKind::AccentRefused {
                section: "colors".to_owned(),
                key: "accent".to_owned(),
                value: "#202020".to_owned(),
                reason: AccentRefusal::TooDark,
                used: "corridor".to_owned(),
            },
        );
        assert_eq!(
            settings_text(&refused),
            "line 4: [colors] accent '#202020' is too dark to read on the bar; using corridor"
        );
        let clamped = Diagnostic::new(
            5,
            DiagnosticKind::SeedClamped {
                section: "colors".to_owned(),
                key: "surfaces".to_owned(),
                value: "#FF8000".to_owned(),
                used: "#1F1205".to_owned(),
            },
        );
        assert_eq!(
            settings_text(&clamped),
            concat!(
                "line 5: [colors] surfaces '#FF8000' is outside the range that keeps text ",
                "readable; drawn as #1F1205"
            )
        );
    }
}
