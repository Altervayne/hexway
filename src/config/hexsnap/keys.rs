//! Hexsnap's closed key table: every key of `[capture]`, `[save]`, `[record]`
//! and `[history]` in its `settings.ini`, with its default. A key absent or blank
//! reads as its default and is never written back; a value that does not read
//! falls back to the default, reported. The one number, the countdown, is
//! clamped into its range and reported.
//! Values are the file's English tokens in every language.

// -- Crate Imports --
use super::capture_after::{CaptureAfter, read_after};
use super::tokens::{SNIP_OPENS, SnipOpens, parse_token};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::StoreOperation;
use crate::config::start::HotkeySetting;
use crate::config::values::{clamp_reported, parse_bool, read_value, report_unknown_keys};

const SECTION_HEXSNAP: &str = "hexsnap";
const KEY_SCHEMA: &str = "schema";
const SECTION_CAPTURE: &str = "capture";
const SECTION_SAVE: &str = "save";
const SECTION_RECORD: &str = "record";
const SECTION_HISTORY: &str = "history";

/// The countdown's range in whole seconds; 0 is none.
const COUNTDOWN_RANGE: (i64, i64) = (0, 30);
const EXPECTED_COUNTDOWN: &str = "a whole number of seconds, 0 to 30";

// #################
// # The key table #
// #################

/// Every key Hexsnap's settings hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexsnapKey {
    Hotkey,
    SnipOpens,
    Save,
    PrintScreen,
    FindControls,
    Snap,
    After,
    SaveFolder,
    Countdown,
    Microphone,
    SystemSound,
    Pointer,
    RecordFolder,
    KeepText,
}

/// One row: the key, its section, its name, and its default as written. The
/// folders' default is no text at all: the Screenshots and Videos folders.
const KEYS: [(HexsnapKey, &str, &str, &str); 14] = [
    (HexsnapKey::Hotkey, SECTION_CAPTURE, "hotkey", "none"),
    (HexsnapKey::SnipOpens, SECTION_CAPTURE, "snip_opens", "hexsnap"),
    (HexsnapKey::Save, SECTION_CAPTURE, "save", "true"),
    (HexsnapKey::PrintScreen, SECTION_CAPTURE, "print_screen", "false"),
    (HexsnapKey::FindControls, SECTION_CAPTURE, "find_controls", "false"),
    (HexsnapKey::Snap, SECTION_CAPTURE, "snap", "true"),
    (HexsnapKey::After, SECTION_CAPTURE, "after", "editor"),
    (HexsnapKey::SaveFolder, SECTION_SAVE, "folder", ""),
    (HexsnapKey::Countdown, SECTION_RECORD, "countdown", "3"),
    (HexsnapKey::Microphone, SECTION_RECORD, "microphone", "false"),
    (HexsnapKey::SystemSound, SECTION_RECORD, "system_sound", "false"),
    (HexsnapKey::Pointer, SECTION_RECORD, "pointer", "true"),
    (HexsnapKey::RecordFolder, SECTION_RECORD, "folder", ""),
    (HexsnapKey::KeepText, SECTION_HISTORY, "keep_text", "false"),
];

/// Whether the key `name` of `section` is one Hexsnap's file holds. A section
/// of its own is any key of it; `[history]` is shared with Hexway's own file,
/// so only the keys named here are Hexsnap's.
pub fn is_hexsnap_key(section: &str, name: &str) -> bool {
    KEYS.iter().any(|row| row.1.eq_ignore_ascii_case(section) && (row.1 != SECTION_HISTORY || row.2.eq_ignore_ascii_case(name)))
}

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
    #[cfg(test)]
    pub fn default_text(self) -> &'static str {
        self.row().3
    }

    /// The operation that takes this key out of the file, so its default
    /// applies again.
    pub fn removal(self) -> StoreOperation {
        StoreOperation::RemoveKey { section: self.section().to_owned(), key: self.name().to_owned() }
    }

    /// The operation that writes `value` for this key. The folders are written
    /// only through `folder_operation` and `record_folder_operation`, which
    /// can also take them away. The countdown is written through
    /// `countdown_operation`, so a stored value is always in range.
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
pub fn folder_operation(folder: Option<&str>) -> StoreOperation {
    match folder {
        Some(text) => HexsnapKey::SaveFolder.operation(text),
        None => StoreOperation::RemoveKey {
            section: SECTION_SAVE.to_owned(),
            key: HexsnapKey::SaveFolder.name().to_owned(),
        },
    }
}

/// The operation that makes `folder` the recordings folder, or, for `None`,
/// takes the key away so recordings go to Videos\Screen Recordings again.
pub fn record_folder_operation(folder: Option<&str>) -> StoreOperation {
    match folder {
        Some(text) => HexsnapKey::RecordFolder.operation(text),
        None => StoreOperation::RemoveKey {
            section: SECTION_RECORD.to_owned(),
            key: HexsnapKey::RecordFolder.name().to_owned(),
        },
    }
}

/// The operation that stores a countdown of `seconds`, clamped into range. A
/// change on the pre-record bar is written through this and becomes the
/// stored value.
pub fn countdown_operation(seconds: u32) -> StoreOperation {
    let seconds = i64::from(seconds).clamp(COUNTDOWN_RANGE.0, COUNTDOWN_RANGE.1);
    HexsnapKey::Countdown.operation(&seconds.to_string())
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
    /// Whether the Print Screen key opens Hexsnap.
    pub print_screen: bool,
    /// Whether smart selection also asks UI Automation for controls.
    pub find_controls: bool,
    /// Whether a drawn or moved area pulls to nearby edges; Ctrl flips it for one gesture.
    pub snap: bool,
    /// What a Photo capture taken by hand opens once copied and saved.
    pub after: CaptureAfter,
}

/// What a recording does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSettings {
    /// Whole seconds before recording starts, 0 to 30; 0 is none.
    pub countdown: u32,
    pub microphone: bool,
    pub system_sound: bool,
    /// Whether the pointer is in the recording.
    pub pointer: bool,
    /// The folder as written, `%VAR%` kept; `None` is Videos\Screen Recordings.
    pub folder: Option<String>,
}

impl Default for RecordSettings {
    fn default() -> RecordSettings {
        RecordSettings { countdown: 3, microphone: false, system_sound: false, pointer: true, folder: None }
    }
}

/// Every setting of Hexsnap's file, defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HexsnapSettings {
    pub capture: CaptureSettings,
    /// The folder as written, `%VAR%` kept; `None` is the Screenshots folder.
    pub save_folder: Option<String>,
    pub record: RecordSettings,
    /// Whether text read from the screen is kept in full in the history;
    /// off keeps only its line and character counts.
    pub keep_text: bool,
}

impl Default for HexsnapSettings {
    fn default() -> HexsnapSettings {
        HexsnapSettings {
            keep_text: false,
            capture: CaptureSettings {
                hotkey: HotkeySetting::Off,
                snip_opens: SnipOpens::Hexsnap,
                save: true,
                print_screen: false,
                find_controls: false,
                snap: true,
                after: CaptureAfter::default(),
            },
            save_folder: None,
            record: RecordSettings::default(),
        }
    }
}

/// Read the settings of `document`, reporting each value that does not read
/// and each key or section the file does not know.
pub(in crate::config) fn read_settings(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> HexsnapSettings {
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
        } else if name.eq_ignore_ascii_case(SECTION_RECORD) {
            read_record(section, &mut settings.record, diagnostics);
        } else if name.eq_ignore_ascii_case(SECTION_HISTORY) {
            report_unknown_keys(section, &names_in(SECTION_HISTORY), diagnostics);
            if let Some((keep, _)) = read_value(section, "keep_text", parse_bool, false, diagnostics) {
                settings.keep_text = keep;
            }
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
    if let Some((print_screen, _)) = read_value(section, "print_screen", parse_bool, false, diagnostics) {
        capture.print_screen = print_screen;
    }
    if let Some((find_controls, _)) = read_value(section, "find_controls", parse_bool, false, diagnostics) {
        capture.find_controls = find_controls;
    }
    if let Some((snap, _)) = read_value(section, "snap", parse_bool, true, diagnostics) {
        capture.snap = snap;
    }
    capture.after = read_after(section, diagnostics);
}

fn read_record(section: &IniSection, record: &mut RecordSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_RECORD), diagnostics);
    let whole = |text: &str| text.parse::<i64>().map_err(|_| EXPECTED_COUNTDOWN);
    if let Some((seconds, entry)) = read_value(section, "countdown", whole, 3, diagnostics) {
        let (minimum, maximum) = COUNTDOWN_RANGE;
        let clamped = clamp_reported(section, entry, seconds, minimum, maximum, diagnostics);
        record.countdown = u32::try_from(clamped).unwrap_or_default();
    }
    if let Some((microphone, _)) = read_value(section, "microphone", parse_bool, false, diagnostics) {
        record.microphone = microphone;
    }
    if let Some((system_sound, _)) = read_value(section, "system_sound", parse_bool, false, diagnostics) {
        record.system_sound = system_sound;
    }
    if let Some((pointer, _)) = read_value(section, "pointer", parse_bool, true, diagnostics) {
        record.pointer = pointer;
    }
    let folder = read_value(section, "folder", |text| Ok(text.to_owned()), "", diagnostics);
    record.folder = folder.map(|(text, _)| text);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        HexsnapKey, HexsnapSettings, KEYS, countdown_operation, folder_operation, read_settings, record_folder_operation,
    };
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
        let blank = "[capture]\nhotkey =\nsnip_opens =\nsave =\nprint_screen =\nfind_controls =\nsnap =\nafter =\n[save]\nfolder =\n\
                     [record]\ncountdown =\nmicrophone =\nsystem_sound =\npointer =\nfolder =\n[history]\nkeep_text =\n";
        assert_eq!(read(blank), (defaults.clone(), Vec::new()));
        assert_eq!(defaults.capture.hotkey.canonical_text(), HexsnapKey::Hotkey.default_text());
        assert_eq!(defaults.capture.snip_opens.token(), HexsnapKey::SnipOpens.default_text());
        assert_eq!(defaults.capture.save.to_string(), HexsnapKey::Save.default_text());
        assert_eq!(defaults.save_folder, None);
        assert_eq!(HexsnapKey::SaveFolder.default_text(), "");
        let record = &defaults.record;
        assert_eq!(defaults.capture.print_screen.to_string(), HexsnapKey::PrintScreen.default_text());
        assert_eq!(defaults.capture.find_controls.to_string(), HexsnapKey::FindControls.default_text());
        assert_eq!(defaults.capture.snap.to_string(), HexsnapKey::Snap.default_text());
        assert_eq!(defaults.capture.after.token(), HexsnapKey::After.default_text());
        assert_eq!(record.countdown.to_string(), HexsnapKey::Countdown.default_text());
        assert_eq!(record.microphone.to_string(), HexsnapKey::Microphone.default_text());
        assert_eq!(record.system_sound.to_string(), HexsnapKey::SystemSound.default_text());
        assert_eq!(record.pointer.to_string(), HexsnapKey::Pointer.default_text());
        assert_eq!((record.countdown, record.pointer, record.folder.as_deref()), (3, true, None));
        assert_eq!(HexsnapKey::RecordFolder.default_text(), "");
        assert_eq!(defaults.keep_text.to_string(), HexsnapKey::KeepText.default_text());
    }

    #[test]
    fn keeping_text_is_off_by_default_reads_in_any_case_and_a_value_that_is_no_switch_reads_off_reported() {
        assert!(!read("").0.keep_text);
        assert!(read("[history]\nkeep_text = TRUE\n").0.keep_text);
        assert!(!read("[history]\nkeep_text = off\n").0.keep_text);
        for text in ["maybe", "2", "sometimes"] {
            let (settings, diagnostics) = read(&format!("[history]\nkeep_text = {text}\n"));
            assert!(!settings.keep_text, "{text}");
            assert!(
                matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key, .. }, .. }] if key == "keep_text"),
                "{text}: {diagnostics:?}"
            );
        }
        let (_, unknown) = read("[history]\nhotkey = f9\n");
        assert!(matches!(&unknown[..], [Diagnostic { kind: DiagnosticKind::UnknownKey { key, .. }, .. }] if key == "hotkey"));
        let written = StoreOperation::SetKey { section: "history".to_owned(), key: "keep_text".to_owned(), value: "true".to_owned() };
        assert_eq!(HexsnapKey::KeepText.operation("true"), written);
    }

    #[test]
    fn snapping_is_on_by_default_reads_in_any_case_and_a_value_that_is_no_switch_reads_on_reported() {
        assert!(read("").0.capture.snap);
        assert!(!read("[capture]\nsnap = OFF\n").0.capture.snap);
        assert!(read("[capture]\nsnap = Yes\n").0.capture.snap);
        let (settings, diagnostics) = read("[capture]\nsnap = sometimes\n");
        assert!(settings.capture.snap, "the default stands");
        assert!(
            matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key, .. }, .. }] if key == "snap"),
            "{diagnostics:?}"
        );
        let written = StoreOperation::SetKey { section: "capture".to_owned(), key: "snap".to_owned(), value: "false".to_owned() };
        assert_eq!(HexsnapKey::Snap.operation("false"), written, "the bar's button writes it where the row does");
    }

    #[test]
    fn the_record_keys_read_in_any_case_and_the_folder_is_kept_as_written() {
        let (settings, diagnostics) = read(
            "[capture]\nprint_screen = YES\nfind_controls = on\n\
             [record]\ncountdown = 10\nmicrophone = true\nsystem_sound = 1\npointer = no\n\
             folder = %USERPROFILE%\\Videos\\Mine\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!((settings.capture.print_screen, settings.capture.find_controls), (true, true));
        let record = settings.record;
        assert_eq!((record.countdown, record.microphone, record.system_sound, record.pointer), (10, true, true, false));
        assert_eq!(record.folder.as_deref(), Some(r"%USERPROFILE%\Videos\Mine"));
        assert_eq!(settings.save_folder, None, "the two folders are apart");
    }

    #[test]
    fn the_countdown_is_clamped_into_zero_to_thirty_and_reported() {
        for (text, seconds, reported) in
            [("0", 0, 0), ("30", 30, 0), ("3", 3, 0), ("31", 30, 1), ("-1", 0, 1), ("99999", 30, 1)]
        {
            let (settings, diagnostics) = read(&format!("[record]\ncountdown = {text}\n"));
            assert_eq!(settings.record.countdown, seconds, "{text}");
            assert_eq!(diagnostics.len(), reported, "{text}: {diagnostics:?}");
            assert!(
                diagnostics.iter().all(|found| matches!(found.kind, DiagnosticKind::ValueOutOfRange { .. })),
                "{text}: {diagnostics:?}"
            );
        }
        for text in ["soon", "2.5", "3s", "99999999999999999999"] {
            let (settings, diagnostics) = read(&format!("[record]\ncountdown = {text}\n"));
            assert_eq!(settings, HexsnapSettings::default(), "{text}");
            assert!(
                matches!(&diagnostics[..], [Diagnostic { kind: DiagnosticKind::InvalidValue { key, .. }, .. }] if key == "countdown"),
                "{text}: {diagnostics:?}"
            );
        }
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
            ("[capture]\nprint_screen = maybe\n", "print_screen"),
            ("[capture]\nfind_controls = 2\n", "find_controls"),
            ("[record]\nmicrophone = loud\n", "microphone"),
            ("[record]\nsystem_sound = maybe\n", "system_sound"),
            ("[record]\npointer = arrow\n", "pointer"),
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
             [picker]\nzoom = 4\n[look]\nform = docked\n\
             [record]\nfps = 60\n",
        );
        let found: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::UnknownKey { key, .. } => key.clone(),
                DiagnosticKind::UnknownSection { name } => format!("[{name}]"),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(found, ["flavour", "delay", "format", "[picker]", "[look]", "fps"]);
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
        assert_eq!(record_folder_operation(Some(r"D:\Clips")), HexsnapKey::RecordFolder.operation(r"D:\Clips"));
        assert_eq!(
            record_folder_operation(None),
            StoreOperation::RemoveKey { section: "record".to_owned(), key: "folder".to_owned() }
        );
        assert_eq!(
            countdown_operation(5),
            StoreOperation::SetKey { section: "record".to_owned(), key: "countdown".to_owned(), value: "5".to_owned() }
        );
        assert_eq!(countdown_operation(500), HexsnapKey::Countdown.operation("30"));
        assert_eq!(countdown_operation(0), HexsnapKey::Countdown.operation("0"));
    }
}
