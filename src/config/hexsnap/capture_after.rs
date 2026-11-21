//! What a Photo capture taken by hand opens once it is copied and saved:
//! `[capture] after` in Hexsnap's `settings.ini`. `editor` opens the
//! Hexsnap editor on it; `chip` shows the capture's chip. An absent or blank
//! key reads the default and is never written back. Any other word reads
//! `editor`, reported once: a token from a newer build still opens the
//! editor rather than nothing.

// -- Crate Imports --
use super::tokens::{parse_token, token_of};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

/// The key's name in `[capture]`.
const KEY_AFTER: &str = "after";
const EXPECTED_AFTER: &str = "editor or chip";

/// What a Photo capture taken by hand opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureAfter {
    /// The Hexsnap editor, on the capture's screen, in front. What an absent
    /// or blank key reads.
    #[default]
    Editor,
    /// The capture's chip.
    Chip,
}

const CAPTURE_AFTER: [(CaptureAfter, &str); 2] = [(CaptureAfter::Editor, "editor"), (CaptureAfter::Chip, "chip")];

impl CaptureAfter {
    pub fn token(self) -> &'static str {
        token_of(&CAPTURE_AFTER, &self)
    }
}

/// The value `[capture] after` reads as in `section`. A word that is
/// neither token is reported and reads `editor`.
pub(super) fn read_after(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> CaptureAfter {
    let parse = parse_token(&CAPTURE_AFTER, EXPECTED_AFTER);
    let unknown = CaptureAfter::Editor;
    if let Some((after, _)) = read_value(section, KEY_AFTER, parse, unknown.token(), diagnostics) {
        return after;
    }
    match section.entry(KEY_AFTER).is_some_and(|entry| !entry.value.is_empty()) {
        true => unknown,
        false => CaptureAfter::default(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::CaptureAfter;
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::hexsnap::keys::{HexsnapKey, read_settings};
    use crate::config::ini::parse;

    fn read(text: &str) -> (CaptureAfter, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let settings = read_settings(&document, &mut diagnostics);
        (settings.capture.after, diagnostics)
    }

    #[test]
    fn an_absent_or_blank_key_reads_the_default_unreported() {
        assert_eq!(read(""), (CaptureAfter::Editor, Vec::new()));
        assert_eq!(read("[capture]\n"), (CaptureAfter::Editor, Vec::new()));
        assert_eq!(read("[capture]\nafter =\n"), (CaptureAfter::Editor, Vec::new()));
        assert_eq!(CaptureAfter::default(), CaptureAfter::Editor);
        assert_eq!(CaptureAfter::default().token(), HexsnapKey::After.default_text());
    }

    #[test]
    fn both_tokens_read_in_any_case_and_are_written_in_lower_case() {
        for (text, after) in [
            ("editor", CaptureAfter::Editor),
            ("EDITOR", CaptureAfter::Editor),
            ("Editor", CaptureAfter::Editor),
            ("chip", CaptureAfter::Chip),
            ("CHIP", CaptureAfter::Chip),
        ] {
            assert_eq!(read(&format!("[capture]\nafter = {text}\n")), (after, Vec::new()), "{text}");
        }
        assert_eq!([CaptureAfter::Editor.token(), CaptureAfter::Chip.token()], ["editor", "chip"]);
    }

    #[test]
    fn an_unknown_word_reads_editor_and_is_reported_once() {
        for text in ["nothing", "copy", "chip_and_editor", "1"] {
            let (after, diagnostics) = read(&format!("[capture]\nafter = {text}\n"));
            assert_eq!(after, CaptureAfter::Editor, "{text}");
            assert!(
                matches!(
                    &diagnostics[..],
                    [Diagnostic { kind: DiagnosticKind::InvalidValue { key, used, .. }, .. }]
                        if key == "after" && used == "editor"
                ),
                "{text}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn the_key_is_hexsnap_s_and_is_written_into_capture() {
        assert!(crate::config::hexsnap::keys::is_hexsnap_key("capture", "after"));
        let written = HexsnapKey::After.operation("editor");
        let expected = crate::config::settings::StoreOperation::SetKey {
            section: "capture".to_owned(),
            key: "after".to_owned(),
            value: "editor".to_owned(),
        };
        assert_eq!(written, expected);
    }
}
