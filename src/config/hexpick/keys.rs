//! Hexpick's closed key table: every key of `[picker]` and `[ruler]` in its
//! `settings.ini`, with its default and its range. A key absent or blank
//! reads as its default and is never written back; a value that does not
//! read falls back to the default and a number out of range is clamped,
//! each reported. Values are the file's English tokens in every language.

// -- Crate Imports --
use super::tokens::{
    COPY_FORMATS, CopyFormat, RULER_MODES, RULER_UNITS, RulerMode, RulerUnit, SAMPLE_SIZES, parse_token,
};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::StoreOperation;
use crate::config::start::HotkeySetting;
use crate::config::values::{clamp_reported, parse_bool, read_value, report_unknown_keys};

pub(super) const SECTION_HEXPICK: &str = "hexpick";
pub(super) const KEY_SCHEMA: &str = "schema";
const SECTION_PICKER: &str = "picker";
const SECTION_RULER: &str = "ruler";

const EXPECTED_WHOLE_NUMBER: &str = "a whole number, 0 or more";

// #################
// # The key table #
// #################

/// Every key Hexpick's settings hold outside its records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexpickKey {
    CopyFormat,
    CopyOnPick,
    SampleSize,
    Zoom,
    PickerHotkey,
    HistorySize,
    RulerMode,
    RulerUnit,
    Snap,
    RulerHotkey,
}

/// One row: the key, its section, its name, and its default as written.
const KEYS: [(HexpickKey, &str, &str, &str); 10] = [
    (HexpickKey::CopyFormat, SECTION_PICKER, "copy_format", "hex"),
    (HexpickKey::CopyOnPick, SECTION_PICKER, "copy_on_pick", "true"),
    (HexpickKey::SampleSize, SECTION_PICKER, "sample_size", "1"),
    (HexpickKey::Zoom, SECTION_PICKER, "zoom", "8"),
    (HexpickKey::PickerHotkey, SECTION_PICKER, "hotkey", "none"),
    (HexpickKey::HistorySize, SECTION_PICKER, "history_size", "50"),
    (HexpickKey::RulerMode, SECTION_RULER, "mode", "spacing"),
    (HexpickKey::RulerUnit, SECTION_RULER, "unit", "px"),
    (HexpickKey::Snap, SECTION_RULER, "snap", "true"),
    (HexpickKey::RulerHotkey, SECTION_RULER, "hotkey", "none"),
];

/// The ranges numbers are clamped into.
pub const ZOOM_RANGE: (u32, u32) = (2, 32);
pub const HISTORY_SIZE_RANGE: (u32, u32) = (0, 500);

impl HexpickKey {
    fn row(self) -> (HexpickKey, &'static str, &'static str, &'static str) {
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

/// What the picker reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickerSettings {
    pub copy_format: CopyFormat,
    pub copy_on_pick: bool,
    /// The side of the square of pixels a pick averages: 1, 3 or 5.
    pub sample_size: u8,
    pub zoom: u32,
    pub hotkey: HotkeySetting,
    /// How many picks the history keeps; 0 keeps none.
    pub history_size: u32,
}

/// What the ruler reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulerSettings {
    pub mode: RulerMode,
    pub unit: RulerUnit,
    pub snap: bool,
    pub hotkey: HotkeySetting,
}

/// Every setting of Hexpick's file, defaults filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexpickSettings {
    pub picker: PickerSettings,
    pub ruler: RulerSettings,
}

impl Default for HexpickSettings {
    fn default() -> HexpickSettings {
        HexpickSettings {
            picker: PickerSettings {
                copy_format: CopyFormat::Hex,
                copy_on_pick: true,
                sample_size: 1,
                zoom: 8,
                hotkey: HotkeySetting::Off,
                history_size: 50,
            },
            ruler: RulerSettings {
                mode: RulerMode::Spacing,
                unit: RulerUnit::Px,
                snap: true,
                hotkey: HotkeySetting::Off,
            },
        }
    }
}

/// Read the settings of `document`, reporting each value that does not read
/// and each key or section the file does not know; `is_record` names the
/// record sections read elsewhere.
pub(super) fn read_settings(
    document: &IniDocument,
    is_record: impl Fn(&str) -> bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> HexpickSettings {
    let mut settings = HexpickSettings::default();
    for section in document.sections() {
        let name = section.name.as_str();
        if name.eq_ignore_ascii_case(SECTION_HEXPICK) {
            report_unknown_keys(section, &[KEY_SCHEMA], diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_PICKER) {
            read_picker(section, &mut settings.picker, diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_RULER) {
            read_ruler(section, &mut settings.ruler, diagnostics);
        } else if !is_record(name) {
            let kind = DiagnosticKind::UnknownSection { name: name.to_owned() };
            diagnostics.push(Diagnostic::new(section.line_number, kind));
        }
    }
    settings
}

fn read_picker(section: &IniSection, picker: &mut PickerSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_PICKER), diagnostics);
    let formats = parse_token(&COPY_FORMATS, "hex, rgb, or hsl");
    if let Some((format, _)) = read_value(section, "copy_format", formats, "hex", diagnostics) {
        picker.copy_format = format;
    }
    if let Some((copy, _)) = read_value(section, "copy_on_pick", parse_bool, true, diagnostics) {
        picker.copy_on_pick = copy;
    }
    let sizes = parse_token(&SAMPLE_SIZES, "1, 3, or 5");
    if let Some((size, _)) = read_value(section, "sample_size", sizes, 1, diagnostics) {
        picker.sample_size = size;
    }
    if let Some(zoom) = read_whole(section, "zoom", ZOOM_RANGE, picker.zoom, diagnostics) {
        picker.zoom = zoom;
    }
    if let Some((hotkey, _)) = read_value(section, "hotkey", HotkeySetting::parse, "none", diagnostics) {
        picker.hotkey = hotkey;
    }
    let history_size = read_whole(section, "history_size", HISTORY_SIZE_RANGE, picker.history_size, diagnostics);
    if let Some(size) = history_size {
        picker.history_size = size;
    }
}

fn read_ruler(section: &IniSection, ruler: &mut RulerSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_RULER), diagnostics);
    let modes = parse_token(&RULER_MODES, "spacing, line, or box");
    if let Some((mode, _)) = read_value(section, "mode", modes, "spacing", diagnostics) {
        ruler.mode = mode;
    }
    let units = parse_token(&RULER_UNITS, "px or dip");
    if let Some((unit, _)) = read_value(section, "unit", units, "px", diagnostics) {
        ruler.unit = unit;
    }
    if let Some((snap, _)) = read_value(section, "snap", parse_bool, true, diagnostics) {
        ruler.snap = snap;
    }
    if let Some((hotkey, _)) = read_value(section, "hotkey", HotkeySetting::parse, "none", diagnostics) {
        ruler.hotkey = hotkey;
    }
}

/// A whole number clamped into `(minimum, maximum)`; a value that is not one
/// reads as absent, reported with `default`.
fn read_whole(
    section: &IniSection,
    key: &str,
    (minimum, maximum): (u32, u32),
    default: u32,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<u32> {
    let parse = |value: &str| value.parse::<u32>().map_err(|_| EXPECTED_WHOLE_NUMBER);
    let (value, entry) = read_value(section, key, parse, default, diagnostics)?;
    Some(clamp_reported(section, entry, value, minimum, maximum, diagnostics))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexpickKey, HexpickSettings, KEYS, read_settings};
    use crate::config::hexpick::tokens::{CopyFormat, RulerMode, RulerUnit};
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::ini::parse;
    use crate::config::settings::StoreOperation;
    use crate::config::start::{HotkeyChord, HotkeyKey, HotkeySetting};

    fn read(text: &str) -> (HexpickSettings, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let settings = read_settings(&document, |name| name.starts_with("palette."), &mut diagnostics);
        (settings, diagnostics)
    }

    #[test]
    fn every_key_absent_or_blank_reads_its_default_unreported() {
        let defaults = HexpickSettings::default();
        assert_eq!(read(""), (defaults, Vec::new()));
        let blank = "[picker]\ncopy_format =\nzoom =\nhotkey =\n[ruler]\nmode =\nsnap =\n";
        assert_eq!(read(blank), (defaults, Vec::new()));
        assert_eq!(defaults.picker.copy_format.token(), HexpickKey::CopyFormat.default_text());
        assert_eq!(defaults.ruler.mode.token(), HexpickKey::RulerMode.default_text());
        assert_eq!(defaults.ruler.unit.token(), HexpickKey::RulerUnit.default_text());
        assert_eq!(defaults.picker.zoom.to_string(), HexpickKey::Zoom.default_text());
        assert_eq!(defaults.picker.history_size.to_string(), HexpickKey::HistorySize.default_text());
        assert_eq!(defaults.picker.hotkey.canonical_text(), HexpickKey::PickerHotkey.default_text());
    }

    #[test]
    fn every_valid_value_reads_in_any_case() {
        let (settings, diagnostics) = read(
            "[picker]\ncopy_format = RGB\ncopy_on_pick = no\nsample_size = 5\nzoom = 16\n\
             hotkey = ctrl+alt+f9\nhistory_size = 0\n[ruler]\nmode = Box\nunit = DIP\nsnap = off\n\
             hotkey = alt+shift+m\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let picker = settings.picker;
        assert_eq!(
            (picker.copy_format, picker.copy_on_pick, picker.sample_size, picker.zoom, picker.history_size),
            (CopyFormat::Rgb, false, 5, 16, 0)
        );
        let chord = |control, alt, shift, key| HotkeySetting::Chord(HotkeyChord { control, alt, shift, key });
        assert_eq!(picker.hotkey, chord(true, true, false, HotkeyKey::Function(9)));
        let ruler = settings.ruler;
        assert_eq!((ruler.mode, ruler.unit, ruler.snap), (RulerMode::Box, RulerUnit::Dip, false));
        assert_eq!(ruler.hotkey, chord(false, true, true, HotkeyKey::Letter(b'M')));
        assert_eq!(read("[picker]\ncopy_format = hsl\n").0.picker.copy_format, CopyFormat::Hsl);
        assert_eq!(read("[ruler]\nmode = line\n").0.ruler.mode, RulerMode::Line);
    }

    #[test]
    fn an_invalid_value_reads_its_default_and_is_reported() {
        for (text, key) in [
            ("[picker]\ncopy_format = oklch\n", "copy_format"),
            ("[picker]\ncopy_format = hex_lower\n", "copy_format"),
            ("[picker]\ncopy_on_pick = maybe\n", "copy_on_pick"),
            ("[picker]\nsample_size = 2\n", "sample_size"),
            ("[picker]\nzoom = -3\n", "zoom"),
            ("[picker]\nhotkey = win+p\n", "hotkey"),
            ("[picker]\nhistory_size = lots\n", "history_size"),
            ("[ruler]\nmode = cross\n", "mode"),
            ("[ruler]\nunit = mm\n", "unit"),
            ("[ruler]\nsnap = 2\n", "snap"),
            ("[ruler]\nhotkey = alt+f4\n", "hotkey"),
        ] {
            let (settings, diagnostics) = read(text);
            assert_eq!(settings, HexpickSettings::default(), "{text:?}");
            assert!(
                matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key: found, .. }, .. }] if found == key),
                "{text:?}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn numbers_out_of_range_are_clamped_and_reported() {
        for (text, zoom, history_size, reported) in [
            ("[picker]\nzoom = 1\nhistory_size = 501\n", 2, 500, 2),
            ("[picker]\nzoom = 99\nhistory_size = 0\n", 32, 0, 1),
            ("[picker]\nzoom = 2\nhistory_size = 500\n", 2, 500, 0),
            ("[picker]\nzoom = 32\n", 32, 50, 0),
        ] {
            let (settings, diagnostics) = read(text);
            assert_eq!((settings.picker.zoom, settings.picker.history_size), (zoom, history_size), "{text:?}");
            assert_eq!(diagnostics.len(), reported, "{text:?}: {diagnostics:?}");
            assert!(
                diagnostics
                    .iter()
                    .all(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::ValueOutOfRange { .. })),
                "{text:?}"
            );
        }
    }

    #[test]
    fn unknown_keys_and_sections_are_reported_and_records_are_not() {
        let (_, diagnostics) = read(
            "[hexpick]\nschema = 1\nflavour = x\n[picker]\ncustom_format = {r}\n[ruler]\ntolerance = 16\n\
             [palette.a]\nname = x\n[look]\nform = docked\n",
        );
        let found: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::UnknownKey { key, .. } => key.clone(),
                DiagnosticKind::UnknownSection { name } => format!("[{name}]"),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(found, ["flavour", "custom_format", "tolerance", "[look]"]);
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
    }
}
