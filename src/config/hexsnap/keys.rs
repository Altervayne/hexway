//! Hexsnap's closed key table: every key of `[capture]` and `[save]` in its
//! `settings.ini`, with its default. A key absent or blank reads as its
//! default and is never written back; a value that does not read falls back
//! to the default, reported. No key here is a number, so none is clamped.
//! Values are the file's English tokens in every language.

// -- Crate Imports --
use super::tokens::{SNIP_OPENS, SnipOpens, parse_token};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::StoreOperation;
use crate::config::start::HotkeySetting;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(super) const SECTION_HEXSNAP: &str = "hexsnap";
pub(super) const KEY_SCHEMA: &str = "schema";
const SECTION_CAPTURE: &str = "capture";
const SECTION_SAVE: &str = "save";

// #################
// # The key table #
// #################

/// Every key Hexsnap's settings hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexsnapKey {
    Hotkey,
    SnipOpens,
    Save,
    SaveFolder,
}

/// One row: the key, its section, its name, and its default as written. The
/// folder's default is no text at all: the Screenshots folder.
const KEYS: [(HexsnapKey, &str, &str, &str); 4] = [
    (HexsnapKey::Hotkey, SECTION_CAPTURE, "hotkey", "none"),
    (HexsnapKey::SnipOpens, SECTION_CAPTURE, "snip_opens", "hexsnap"),
    (HexsnapKey::Save, SECTION_CAPTURE, "save", "true"),
    (HexsnapKey::SaveFolder, SECTION_SAVE, "folder", ""),
];

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexsnap's keys yet"))]
impl HexsnapKey {
    fn row(self) -> (HexsnapKey, &'static str, &'static str, &'static str) {
        *KEYS.iter().find(|row| row.0 == self).expect("every key has a row")
    }

    pub fn section(self) -> &'static str {
        self.row().1
    }

    pub fn name(self) -> &'static str {
        self.row().2
    }

    /// The value an absent key reads as, as the file would spell it.
    pub fn default_text(self) -> &'static str {
        self.row().3
    }

    /// The operation that writes `value` for this key. The folder is written
    /// only through `folder_operation`, which can also take it away.
    pub fn operation(self, value: &str) -> StoreOperation {
        StoreOperation::SetKey {
            section: self.section().to_owned(),
            key: self.name().to_owned(),
            value: value.to_owned(),
        }
    }
}

/// The operation that makes `folder` the save folder, or, for `None`, takes
/// the key away so captures go to the Screenshots folder again.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexsnap's keys yet"))]
pub fn folder_operation(folder: Option<&str>) -> StoreOperation {
    match folder {
        Some(text) => HexsnapKey::SaveFolder.operation(text),
        None => StoreOperation::RemoveKey {
            section: SECTION_SAVE.to_owned(),
            key: HexsnapKey::SaveFolder.name().to_owned(),
        },
    }
}

/// The names of every key of `section`.
fn names_in(section: &str) -> Vec<&'static str> {
    KEYS.iter().filter(|row| row.1 == section).map(|row| row.2).collect()
}

// ##############
// # The values #
// ##############

/// What a capture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureSettings {
    pub hotkey: HotkeySetting,
    pub snip_opens: SnipOpens,
    /// Whether a capture is also saved as a file; it is always copied.
    pub save: bool,
}

/// Every setting of Hexsnap's file, defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HexsnapSettings {
    pub capture: CaptureSettings,
    /// The folder as written, `%VAR%` kept; `None` is the Screenshots folder.
    pub save_folder: Option<String>,
}

impl Default for HexsnapSettings {
    fn default() -> HexsnapSettings {
        HexsnapSettings {
            capture: CaptureSettings { hotkey: HotkeySetting::Off, snip_opens: SnipOpens::Hexsnap, save: true },
            save_folder: None,
        }
    }
}

/// Read the settings of `document`, reporting each value that does not read
/// and each key or section the file does not know.
pub(super) fn read_settings(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> HexsnapSettings {
    let mut settings = HexsnapSettings::default();
    for section in document.sections() {
        let name = section.name.as_str();
        if name.eq_ignore_ascii_case(SECTION_HEXSNAP) {
            report_unknown_keys(section, &[KEY_SCHEMA], diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_CAPTURE) {
            read_capture(section, &mut settings.capture, diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_SAVE) {
            report_unknown_keys(section, &names_in(SECTION_SAVE), diagnostics);
            let folder = read_value(section, "folder", |text| Ok(text.to_owned()), "", diagnostics);
            settings.save_folder = folder.map(|(text, _)| text);
        } else {
            let kind = DiagnosticKind::UnknownSection { name: name.to_owned() };
            diagnostics.push(Diagnostic::new(section.line_number, kind));
        }
    }
    settings
}

fn read_capture(section: &IniSection, capture: &mut CaptureSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_CAPTURE), diagnostics);
    if let Some((hotkey, _)) = read_value(section, "hotkey", HotkeySetting::parse, "none", diagnostics) {
        capture.hotkey = hotkey;
    }
    let opens = parse_token(&SNIP_OPENS, "hexsnap or windows");
    if let Some((snip_opens, _)) = read_value(section, "snip_opens", opens, "hexsnap", diagnostics) {
        capture.snip_opens = snip_opens;
    }
    if let Some((save, _)) = read_value(section, "save", parse_bool, true, diagnostics) {
        capture.save = save;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexsnapKey, HexsnapSettings, KEYS, folder_operation, read_settings};
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::hexsnap::tokens::SnipOpens;
    use crate::config::ini::parse;
    use crate::config::settings::StoreOperation;
    use crate::config::start::{HotkeyChord, HotkeyKey, HotkeySetting};

    fn read(text: &str) -> (HexsnapSettings, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let settings = read_settings(&document, &mut diagnostics);
        (settings, diagnostics)
    }

    #[test]
    fn every_key_absent_or_blank_reads_its_default_unreported() {
        let defaults = HexsnapSettings::default();
        assert_eq!(read(""), (defaults.clone(), Vec::new()));
        let blank = "[capture]\nhotkey =\nsnip_opens =\nsave =\n[save]\nfolder =\n";
        assert_eq!(read(blank), (defaults.clone(), Vec::new()));
        assert_eq!(defaults.capture.hotkey.canonical_text(), HexsnapKey::Hotkey.default_text());
        assert_eq!(defaults.capture.snip_opens.token(), HexsnapKey::SnipOpens.default_text());
        assert_eq!(defaults.capture.save.to_string(), HexsnapKey::Save.default_text());
        assert_eq!(defaults.save_folder, None);
        assert_eq!(HexsnapKey::SaveFolder.default_text(), "");
    }

    #[test]
    fn every_valid_value_reads_in_any_case() {
        let (settings, diagnostics) = read(
            "[capture]\nhotkey = Ctrl+Shift+F9\nsnip_opens = WINDOWS\nsave = no\n\
             [save]\nfolder = %USERPROFILE%\\Pictures\\Shots\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let chord = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Function(9) };
        assert_eq!(settings.capture.hotkey, HotkeySetting::Chord(chord));
        assert_eq!((settings.capture.snip_opens, settings.capture.save), (SnipOpens::Windows, false));
        assert_eq!(settings.save_folder.as_deref(), Some(r"%USERPROFILE%\Pictures\Shots"), "kept as written");
        assert_eq!(read("[capture]\nsnip_opens = hexsnap\n").0.capture.snip_opens, SnipOpens::Hexsnap);
    }

    #[test]
    fn an_invalid_value_reads_its_default_and_is_reported() {
        for (text, key) in [
            ("[capture]\nhotkey = win+s\n", "hotkey"),
            ("[capture]\nhotkey = f9f9\n", "hotkey"),
            ("[capture]\nsnip_opens = snipping\n", "snip_opens"),
            ("[capture]\nsave = maybe\n", "save"),
        ] {
            let (settings, diagnostics) = read(text);
            assert_eq!(settings, HexsnapSettings::default(), "{text:?}");
            assert!(
                matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key: found, .. }, .. }] if found == key),
                "{text:?}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn unknown_keys_and_sections_are_reported() {
        let (_, diagnostics) = read(
            "[hexsnap]\nschema = 1\nflavour = x\n[capture]\ndelay = 3\n[save]\nformat = jpg\n\
             [picker]\nzoom = 4\n[look]\nform = docked\n",
        );
        let found: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::UnknownKey { key, .. } => key.clone(),
                DiagnosticKind::UnknownSection { name } => format!("[{name}]"),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(found, ["flavour", "delay", "format", "[picker]", "[look]"]);
    }

    #[test]
    fn the_table_names_each_key_once_and_writes_it_into_its_section() {
        for (index, (key, section, name, _)) in KEYS.iter().enumerate() {
            let same = KEYS.iter().skip(index + 1).any(|row| row.1 == *section && row.2 == *name);
            assert!(!same, "{section} {name}");
            assert_eq!(
                key.operation("x"),
                StoreOperation::SetKey { section: (*section).to_owned(), key: (*name).to_owned(), value: "x".to_owned() }
            );
        }
        assert_eq!(folder_operation(Some("D:\\Shots")), HexsnapKey::SaveFolder.operation("D:\\Shots"));
        assert_eq!(
            folder_operation(None),
            StoreOperation::RemoveKey { section: "save".to_owned(), key: "folder".to_owned() }
        );
    }
}
