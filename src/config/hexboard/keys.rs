//! Hexboard's closed key table: every key of its `settings.ini` outside the
//! exclusion records, with its default and its range. A key absent or blank
//! reads as its default and is never written back; a value that does not read
//! falls back to the default and a number out of range is clamped, each
//! reported. `[history]` is a section name other files use too, so a key is
//! Hexboard's by its section and name together.

// -- Crate Imports --
use super::exclusions::is_exclusion_record;
use super::tokens::{HidePreviews, HistoryOpens};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::StoreOperation;
use crate::config::start::HotkeySetting;
use crate::config::values::{parse_bool, read_value, read_whole, report_unknown_keys};

const SECTION_HEXBOARD: &str = "hexboard";
const KEY_SCHEMA: &str = "schema";
const SECTION_HISTORY: &str = "history";
const SECTION_KINDS: &str = "kinds";
const SECTION_PRIVACY: &str = "privacy";
const SECTION_OPEN: &str = "open";
const SECTION_HOTKEY: &str = "hotkey";

// #################
// # The key table #
// #################

/// Every key Hexboard's settings hold outside its records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexboardKey {
    Capture,
    /// Whether the person answered Hexboard's question about recording since
    /// it was added.
    Answered,
    MaxItems,
    MaxAgeDays,
    MaxTotalMb,
    MaxItemMb,
    KeepRich,
    KeepImages,
    KeepFiles,
    BuiltinExclusions,
    HidePreviews,
    ClipboardHistory,
    Hotkey,
    WinV,
}

/// One row: the key, its section, its name, and its default as written.
const KEYS: [(HexboardKey, &str, &str, &str); 14] = [
    (HexboardKey::Capture, SECTION_HISTORY, "capture", "false"),
    (HexboardKey::Answered, SECTION_HISTORY, "answered", "false"),
    (HexboardKey::MaxItems, SECTION_HISTORY, "max_items", "500"),
    (HexboardKey::MaxAgeDays, SECTION_HISTORY, "max_age_days", "30"),
    (HexboardKey::MaxTotalMb, SECTION_HISTORY, "max_total_mb", "512"),
    (HexboardKey::MaxItemMb, SECTION_HISTORY, "max_item_mb", "16"),
    (HexboardKey::KeepRich, SECTION_KINDS, "keep_rich", "true"),
    (HexboardKey::KeepImages, SECTION_KINDS, "keep_images", "true"),
    (HexboardKey::KeepFiles, SECTION_KINDS, "keep_files", "true"),
    (HexboardKey::BuiltinExclusions, SECTION_PRIVACY, "builtin_exclusions", "true"),
    (HexboardKey::HidePreviews, SECTION_PRIVACY, "hide_previews", "presenting"),
    (HexboardKey::ClipboardHistory, SECTION_OPEN, "clipboard_history", "hexboard"),
    (HexboardKey::Hotkey, SECTION_HOTKEY, "open", "none"),
    (HexboardKey::WinV, SECTION_HOTKEY, "win_v", "false"),
];

/// The ranges numbers are clamped into.
pub const MAX_ITEMS_RANGE: (u32, u32) = (10, 5000);
pub const MAX_AGE_DAYS_RANGE: (u32, u32) = (0, 3650);
pub const MAX_TOTAL_MB_RANGE: (u32, u32) = (16, 8192);
pub const MAX_ITEM_MB_RANGE: (u32, u32) = (1, 256);

/// Whether the key `name` of `section` is one Hexboard's file holds.
pub fn is_hexboard_key(section: &str, name: &str) -> bool {
    KEYS.iter().any(|row| row.1.eq_ignore_ascii_case(section) && row.2.eq_ignore_ascii_case(name))
}

impl HexboardKey {
    fn row(self) -> (HexboardKey, &'static str, &'static str, &'static str) {
        *KEYS.iter().find(|row| row.0 == self).expect("every key has a row")
    }

    pub fn section(self) -> &'static str {
        self.row().1
    }

    pub fn name(self) -> &'static str {
        self.row().2
    }

    /// The value an absent key reads as, as the file would spell it.
    #[cfg(test)]
    pub fn default_text(self) -> &'static str {
        self.row().3
    }

    /// The operation that takes this key out of the file, so its default
    /// applies again.
    pub fn removal(self) -> StoreOperation {
        StoreOperation::RemoveKey { section: self.section().to_owned(), key: self.name().to_owned() }
    }

    /// The operation that writes `value` for this key.
    pub fn operation(self, value: &str) -> StoreOperation {
        StoreOperation::SetKey {
            section: self.section().to_owned(),
            key: self.name().to_owned(),
            value: value.to_owned(),
        }
    }
}

/// The names of every key of `section`.
fn names_in(section: &str) -> Vec<&'static str> {
    KEYS.iter().filter(|row| row.1 == section).map(|row| row.2).collect()
}

// ##############
// # The values #
// ##############

/// Every setting of Hexboard's file, defaults filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexboardSettings {
    /// Whether copies are recorded, once `answered` says the person was asked.
    pub capture: bool,
    pub answered: bool,
    pub max_items: u32,
    /// 0 keeps items whatever their age.
    pub max_age_days: u32,
    pub max_total_mb: u32,
    /// As written; `item_limit_mb` is the limit that applies.
    pub max_item_mb: u32,
    pub keep_rich: bool,
    pub keep_images: bool,
    pub keep_files: bool,
    pub builtin_exclusions: bool,
    pub hide_previews: HidePreviews,
    pub clipboard_history: HistoryOpens,
    pub hotkey: HotkeySetting,
    pub win_v: bool,
}

impl HexboardSettings {
    /// Whether the person said yes to recording. `capture` without an answer,
    /// as an older file or a hand's edit leaves it, is no yes.
    pub fn says_yes(&self) -> bool {
        self.capture && self.answered
    }

    /// The largest item kept: the written limit, at most half the total.
    pub fn item_limit_mb(&self) -> u32 {
        self.max_item_mb.min(self.max_total_mb / 2)
    }
}

impl Default for HexboardSettings {
    fn default() -> HexboardSettings {
        HexboardSettings {
            capture: false,
            answered: false,
            max_items: 500,
            max_age_days: 30,
            max_total_mb: 512,
            max_item_mb: 16,
            keep_rich: true,
            keep_images: true,
            keep_files: true,
            builtin_exclusions: true,
            hide_previews: HidePreviews::Presenting,
            clipboard_history: HistoryOpens::Hexboard,
            hotkey: HotkeySetting::Off,
            win_v: false,
        }
    }
}

/// Read the settings of `document`, reporting each value that does not read
/// and each key or section the file does not know.
pub(in crate::config) fn read_settings(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> HexboardSettings {
    let mut settings = HexboardSettings::default();
    for section in document.sections() {
        let name = section.name.as_str();
        if name.eq_ignore_ascii_case(SECTION_HEXBOARD) {
            report_unknown_keys(section, &[KEY_SCHEMA], diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_HISTORY) {
            read_history(section, &mut settings, diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_KINDS) {
            report_unknown_keys(section, &names_in(SECTION_KINDS), diagnostics);
            read_switch(section, "keep_rich", &mut settings.keep_rich, diagnostics);
            read_switch(section, "keep_images", &mut settings.keep_images, diagnostics);
            read_switch(section, "keep_files", &mut settings.keep_files, diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_PRIVACY) {
            report_unknown_keys(section, &names_in(SECTION_PRIVACY), diagnostics);
            read_switch(section, "builtin_exclusions", &mut settings.builtin_exclusions, diagnostics);
            let parsed = read_value(section, "hide_previews", HidePreviews::parse, "presenting", diagnostics);
            if let Some((hide, _)) = parsed {
                settings.hide_previews = hide;
            }
        } else if name.eq_ignore_ascii_case(SECTION_OPEN) {
            report_unknown_keys(section, &names_in(SECTION_OPEN), diagnostics);
            let parsed = read_value(section, "clipboard_history", HistoryOpens::parse, "hexboard", diagnostics);
            if let Some((opens, _)) = parsed {
                settings.clipboard_history = opens;
            }
        } else if name.eq_ignore_ascii_case(SECTION_HOTKEY) {
            report_unknown_keys(section, &names_in(SECTION_HOTKEY), diagnostics);
            if let Some((hotkey, _)) = read_value(section, "open", HotkeySetting::parse, "none", diagnostics) {
                settings.hotkey = hotkey;
            }
            read_switch(section, "win_v", &mut settings.win_v, diagnostics);
        } else if !is_exclusion_record(name) {
            let kind = DiagnosticKind::UnknownSection { name: name.to_owned() };
            diagnostics.push(Diagnostic::new(section.line_number, kind));
        }
    }
    settings
}

/// Win+V's switch as `document` spells it; `None` where it does not, so the
/// default is no one's choice.
pub(in crate::config) fn read_win_v(document: &IniDocument) -> Option<bool> {
    let section = document.section(SECTION_HOTKEY)?;
    read_value(section, "win_v", parse_bool, false, &mut Vec::new()).map(|(on, _)| on)
}

fn read_history(section: &IniSection, settings: &mut HexboardSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_HISTORY), diagnostics);
    read_switch(section, "capture", &mut settings.capture, diagnostics);
    read_switch(section, "answered", &mut settings.answered, diagnostics);
    let numbers = [
        ("max_items", MAX_ITEMS_RANGE, &mut settings.max_items),
        ("max_age_days", MAX_AGE_DAYS_RANGE, &mut settings.max_age_days),
        ("max_total_mb", MAX_TOTAL_MB_RANGE, &mut settings.max_total_mb),
        ("max_item_mb", MAX_ITEM_MB_RANGE, &mut settings.max_item_mb),
    ];
    for (key, range, value) in numbers {
        if let Some(read) = read_whole(section, key, range, *value, diagnostics) {
            *value = read;
        }
    }
}

/// Read the switch `key` into `value`, which holds its default.
fn read_switch(section: &IniSection, key: &str, value: &mut bool, diagnostics: &mut Vec<Diagnostic>) {
    if let Some((read, _)) = read_value(section, key, parse_bool, *value, diagnostics) {
        *value = read;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexboardKey, HexboardSettings, KEYS, is_hexboard_key, read_settings};
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::hexboard::tokens::{HidePreviews, HistoryOpens};
    use crate::config::ini::parse;
    use crate::config::settings::StoreOperation;
    use crate::config::start::{HotkeyChord, HotkeyKey, HotkeySetting};

    fn read(text: &str) -> (HexboardSettings, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let settings = read_settings(&document, &mut diagnostics);
        (settings, diagnostics)
    }

    /// A file holding `value` for `key` and nothing else.
    fn one(key: HexboardKey, value: &str) -> (HexboardSettings, Vec<Diagnostic>) {
        read(&format!("[{}]\n{} = {value}\n", key.section(), key.name()))
    }

    #[test]
    fn every_default_is_its_table_value_and_reads_so_when_absent_or_blank() {
        let defaults = HexboardSettings::default();
        assert_eq!(read(""), (defaults, Vec::new()));
        for (key, ..) in KEYS {
            assert_eq!(one(key, ""), (defaults, Vec::new()), "{key:?}");
            assert_eq!(one(key, key.default_text()), (defaults, Vec::new()), "{key:?}");
        }
        let texts = [
            (HexboardKey::Capture, defaults.capture.to_string()),
            (HexboardKey::Answered, defaults.answered.to_string()),
            (HexboardKey::MaxItems, defaults.max_items.to_string()),
            (HexboardKey::MaxAgeDays, defaults.max_age_days.to_string()),
            (HexboardKey::MaxTotalMb, defaults.max_total_mb.to_string()),
            (HexboardKey::MaxItemMb, defaults.max_item_mb.to_string()),
            (HexboardKey::KeepRich, defaults.keep_rich.to_string()),
            (HexboardKey::KeepImages, defaults.keep_images.to_string()),
            (HexboardKey::KeepFiles, defaults.keep_files.to_string()),
            (HexboardKey::BuiltinExclusions, defaults.builtin_exclusions.to_string()),
            (HexboardKey::HidePreviews, defaults.hide_previews.token().to_owned()),
            (HexboardKey::ClipboardHistory, defaults.clipboard_history.token().to_owned()),
            (HexboardKey::Hotkey, defaults.hotkey.canonical_text()),
            (HexboardKey::WinV, defaults.win_v.to_string()),
        ];
        assert_eq!(texts.len(), KEYS.len());
        for (key, text) in texts {
            assert_eq!(text, key.default_text(), "{key:?}");
        }
    }

    #[test]
    fn every_valid_value_reads_in_any_case() {
        let (settings, diagnostics) = read(
            "[hexboard]\nschema = 1\n[history]\ncapture = YES\nanswered = On\nmax_items = 10\nmax_age_days = 0\nmax_total_mb = 8192\n\
             max_item_mb = 256\n[kinds]\nkeep_rich = off\nkeep_images = no\nkeep_files = 0\n[privacy]\n\
             builtin_exclusions = False\nhide_previews = ALWAYS\n[open]\nclipboard_history = Windows\n[hotkey]\n\
             open = ctrl+alt+f9\nwin_v = on\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let chord = HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Function(9) };
        let expected = HexboardSettings {
            capture: true,
            answered: true,
            max_items: 10,
            max_age_days: 0,
            max_total_mb: 8192,
            max_item_mb: 256,
            keep_rich: false,
            keep_images: false,
            keep_files: false,
            builtin_exclusions: false,
            hide_previews: HidePreviews::Always,
            clipboard_history: HistoryOpens::Windows,
            hotkey: HotkeySetting::Chord(chord),
            win_v: true,
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn only_a_yes_the_person_was_asked_for_is_one() {
        for (text, yes) in [
            ("[history]\ncapture = true\nanswered = true\n", true),
            ("[history]\ncapture = true\n", false),
            ("[history]\ncapture = true\nanswered = perhaps\n", false),
            ("[history]\nanswered = true\n", false),
            ("", false),
        ] {
            assert_eq!(read(text).0.says_yes(), yes, "{text:?}");
        }
    }

    #[test]
    fn an_invalid_value_reads_its_default_and_is_reported() {
        for (key, ..) in KEYS {
            let (settings, diagnostics) = one(key, "perhaps");
            assert_eq!(settings, HexboardSettings::default(), "{key:?}");
            assert!(
                matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key: found, .. }, .. }] if found == key.name()),
                "{key:?}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn numbers_out_of_range_are_clamped_and_reported() {
        type Case = (HexboardKey, fn(&HexboardSettings) -> u32, [(&'static str, u32, usize); 4]);
        let cases: [Case; 4] = [
            (HexboardKey::MaxItems, |read| read.max_items, [("9", 10, 1), ("10", 10, 0), ("5000", 5000, 0), ("5001", 5000, 1)]),
            (HexboardKey::MaxAgeDays, |read| read.max_age_days, [("0", 0, 0), ("1", 1, 0), ("3650", 3650, 0), ("3651", 3650, 1)]),
            (HexboardKey::MaxTotalMb, |read| read.max_total_mb, [("15", 16, 1), ("16", 16, 0), ("8192", 8192, 0), ("9000", 8192, 1)]),
            (HexboardKey::MaxItemMb, |read| read.max_item_mb, [("0", 1, 1), ("1", 1, 0), ("256", 256, 0), ("257", 256, 1)]),
        ];
        for (key, field, values) in cases {
            for (text, expected, reported) in values {
                let (settings, diagnostics) = one(key, text);
                assert_eq!(field(&settings), expected, "{key:?} {text}");
                assert_eq!(diagnostics.len(), reported, "{key:?} {text}: {diagnostics:?}");
                assert!(diagnostics.iter().all(|found| matches!(found.kind, DiagnosticKind::ValueOutOfRange { .. })));
            }
        }
    }

    #[test]
    fn an_item_is_at_most_half_the_total_and_the_written_limit_stands() {
        let (settings, diagnostics) = read("[history]\nmax_total_mb = 16\nmax_item_mb = 256\n");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!((settings.max_item_mb, settings.item_limit_mb()), (256, 8));
        assert_eq!(HexboardSettings::default().item_limit_mb(), 16);
    }

    #[test]
    fn unknown_keys_and_sections_are_reported_and_records_are_not() {
        let (_, diagnostics) = read(
            "[hexboard]\nflavour = x\n[history]\nhotkey = f9\n[exclude.a]\nprocess = a.exe\n[look]\nform = docked\n",
        );
        let found: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::UnknownKey { key, .. } => key.clone(),
                DiagnosticKind::UnknownSection { name } => format!("[{name}]"),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(found, ["flavour", "hotkey", "[look]"]);
    }

    #[test]
    fn the_table_names_each_key_once_and_writes_it_into_its_section() {
        for (index, (key, section, name, _)) in KEYS.iter().enumerate() {
            let same = KEYS.iter().skip(index + 1).any(|row| row.1 == *section && row.2 == *name);
            assert!(!same, "{section} {name}");
            assert!(is_hexboard_key(&section.to_ascii_uppercase(), name), "{section} {name}");
            assert_eq!(
                key.operation("x"),
                StoreOperation::SetKey { section: (*section).to_owned(), key: (*name).to_owned(), value: "x".to_owned() }
            );
            assert_eq!(
                key.removal(),
                StoreOperation::RemoveKey { section: (*section).to_owned(), key: (*name).to_owned() }
            );
        }
        for (section, name) in [("history", "hotkey"), ("history", "keep_text"), ("capture", "hotkey")] {
            assert!(!is_hexboard_key(section, name), "{section} {name}");
        }
    }
}
