//! A side module's `settings.ini` store, Hexpick's, Hexspan's or Hexsnap's:
//! the file kept as its decoded lines, with the settings and favourites read
//! from them (Hexsnap's file holds its own keys and no favourites). Edits are the shipped store operations on those lines, so every
//! line the app does not edit goes back as it was read. The file's header
//! names its product: a file without its own header (`[hexpick]`,
//! `[hexspan]`) may be anyone's and is read but never saved, and a file that
//! carries `[hexway]` is Hexway's and is never saved here. A file with no
//! section and no key is new: its first save adds the header below its
//! comments. A save holds the writer lock from the check of the file on disk
//! to the rename.

// -- Crate Imports --
use super::favourites::{Palette, is_favourite_record, read_palettes};
use super::keys::{HexpickSettings, KEY_SCHEMA, read_settings};
use super::side_file::{HEXPICK_FILE, HEXSNAP_FILE, SideFile};
use crate::config::decode::{DecodedLine, DecodedText, TextEncoding, UndecodableFile, decode};
use crate::config::diagnostic::Diagnostic;
use crate::config::hexsnap::{HexsnapSettings, read_snap_settings};
use crate::config::ini::{IniDocument, parse};
use crate::config::line_kind::{LineKind, classify_line};
use crate::config::record_span::RecordHealth;
use crate::config::settings::{Change, EditRefused, LineEditor, SaveSnapshot, StoreOperation, StoreSource};
use crate::config::write_lock::LockRefused;

/// The header of Hexway's own `settings.ini`.
const SECTION_HEXWAY: &str = "hexway";
// The only schema this build writes.
const SUPPORTED_SCHEMA: &str = "1";
// What a faulted `[hexpick]` reports as its schema.
const UNREADABLE_SCHEMA: &str = "unreadable";

/// A new file's lines: the comment naming it, a blank line, its header and
/// its schema.
fn fresh_file_lines(file: SideFile) -> [String; 4] {
    [
        format!(
            "; {0} settings. {0} saves changes made in the app here, and keeps your own edits and comments.",
            file.folder
        ),
        String::new(),
        format!("[{}]", file.header),
        format!("schema = {SUPPORTED_SCHEMA}"),
    ]
}

// ############
// # Refusals #
// ############

/// Why a save is not attempted. The file on disk was not touched.
#[derive(Debug)]
pub enum HexpickRefused {
    FailedToLoad,
    NoSettingsPath,
    UndecodableLines { line: usize },
    /// The file has no header of its own, so it may be another program's.
    MissingHeader,
    /// The file carries `[hexway]`: Hexway's settings in Hexpick's folder.
    HexwayFile,
    /// Hexsnap's file carries `[hexpick]`: Hexpick's settings in Hexsnap's folder.
    HexpickFile,
    UnsupportedSchema { found: String },
    /// Another writer holds the lock, or it could not be taken.
    #[cfg_attr(not(test), expect(dead_code, reason = "the app saves through snapshots, whose lock outcome is `HexpickSave::Locked`"))]
    Locked(LockRefused),
}

impl std::fmt::Display for HexpickRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HexpickRefused::FailedToLoad => formatter.write_str("the file did not load"),
            HexpickRefused::NoSettingsPath => formatter.write_str("there is nowhere to save it"),
            HexpickRefused::UndecodableLines { line } => write!(formatter, "line {line} does not decode"),
            HexpickRefused::MissingHeader => formatter.write_str("the file has no header of its own"),
            HexpickRefused::HexwayFile => formatter.write_str("the file is Hexway's"),
            HexpickRefused::HexpickFile => formatter.write_str("the file is Hexpick's"),
            HexpickRefused::UnsupportedSchema { found } => write!(formatter, "schema {found} is not one this build writes"),
            HexpickRefused::Locked(refused) => refused.fmt(formatter),
        }
    }
}

/// What the header says of a file that may not be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HeaderFault {
    MissingHeader,
    HexwayFile,
    HexpickFile,
    UnsupportedSchema(String),
}

// #########
// # Store #
// #########

/// The lines of a side module's `settings.ini` and what they say.
#[derive(Clone, Debug)]
pub struct HexpickStore {
    /// Whose file it is: its header, folder and name.
    file: SideFile,
    source: StoreSource,
    encoding: TextEncoding,
    lines: Vec<DecodedLine>,
    settings: HexpickSettings,
    /// Hexsnap's settings, read only from Hexsnap's file.
    snap: HexsnapSettings,
    palettes: Vec<Palette>,
    header_fault: Option<HeaderFault>,
}

impl HexpickStore {
    /// An empty store of `file` from a source that carries no lines.
    pub fn empty(file: SideFile, source: StoreSource) -> HexpickStore {
        HexpickStore::from_lines(file, (source, TextEncoding::Utf8), Vec::new(), &mut Vec::new())
    }

    /// A store of `file` from its bytes, or from no file.
    pub(in crate::config) fn from_bytes(
        file: SideFile,
        bytes: Option<&[u8]>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<HexpickStore, UndecodableFile> {
        let Some(bytes) = bytes else {
            return Ok(HexpickStore::empty(file, StoreSource::Absent));
        };
        let DecodedText { encoding, lines } = decode(bytes)?;
        Ok(HexpickStore::from_lines(file, (StoreSource::Loaded, encoding), lines, diagnostics))
    }

    fn from_lines(
        file: SideFile,
        (source, encoding): (StoreSource, TextEncoding),
        lines: Vec<DecodedLine>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> HexpickStore {
        let fresh = holds_nothing(&lines);
        let text = DecodedText { encoding, lines };
        let document = parse(&text, diagnostics);
        // Hexsnap's file has its own keys and no favourites.
        let (settings, snap, palettes) = if file == HEXSNAP_FILE {
            (HexpickSettings::default(), read_snap_settings(&document, diagnostics), Vec::new())
        } else {
            let settings = read_settings(&document, file.header, is_favourite_record, diagnostics);
            (settings, HexsnapSettings::default(), read_palettes(&document, diagnostics))
        };
        HexpickStore {
            file,
            source,
            encoding: text.encoding,
            lines: text.lines,
            settings,
            snap,
            palettes,
            header_fault: if fresh { None } else { header_fault(&document, file.header) },
        }
    }

    /// Whose file it is.
    pub fn file(&self) -> SideFile {
        self.file
    }

    #[cfg(test)]
    pub fn source(&self) -> StoreSource {
        self.source
    }

    /// Every setting, defaults filled in.
    pub fn settings(&self) -> &HexpickSettings {
        &self.settings
    }

    /// Hexsnap's settings, defaults filled in; the defaults for any other
    /// file.
    pub fn snap_settings(&self) -> &HexsnapSettings {
        &self.snap
    }

    /// The favourites' palettes, in order.
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }

    /// A copy of this store with `operations` applied in order, all of them
    /// or none. A store with no file starts from the lines of a fresh file.
    #[cfg(test)]
    pub fn with_operations(&self, operations: &[StoreOperation]) -> Result<HexpickStore, EditRefused> {
        self.with_changes(operations).map(|(store, _)| store)
    }

    /// The same, with what each operation changed, for undo.
    pub fn with_changes(&self, operations: &[StoreOperation]) -> Result<(HexpickStore, Vec<Change>), EditRefused> {
        let mut editor = self.editor();
        let mut changes = Vec::new();
        for operation in operations {
            changes.extend(editor.apply(operation)?);
        }
        let lines = editor.into_lines();
        let store = HexpickStore::from_lines(self.file, (self.source, self.encoding), lines, &mut Vec::new());
        Ok((store, changes))
    }

    /// An editor over a copy of the lines a save starts from.
    pub(in crate::config) fn editor(&self) -> LineEditor {
        LineEditor::new(self.encoding, self.lines_to_write())
    }

    /// Why this store may not be saved; `None` when it may.
    pub fn save_refusal(&self) -> Option<HexpickRefused> {
        match self.source {
            StoreSource::FailedToLoad => return Some(HexpickRefused::FailedToLoad),
            StoreSource::Unavailable => return Some(HexpickRefused::NoSettingsPath),
            StoreSource::Absent | StoreSource::Loaded => {}
        }
        if let Some(index) = self.lines.iter().position(|line| !line.is_valid()) {
            return Some(HexpickRefused::UndecodableLines { line: index + 1 });
        }
        self.header_fault.clone().map(|fault| match fault {
            HeaderFault::MissingHeader => HexpickRefused::MissingHeader,
            HeaderFault::HexwayFile => HexpickRefused::HexwayFile,
            HeaderFault::HexpickFile => HexpickRefused::HexpickFile,
            HeaderFault::UnsupportedSchema(found) => HexpickRefused::UnsupportedSchema { found },
        })
    }

    /// The lines a save starts from: a new file's gain the header, after
    /// the comments it already holds.
    fn lines_to_write(&self) -> Vec<DecodedLine> {
        let line = |text: &String| DecodedLine::from_text(text.clone());
        let fresh = fresh_file_lines(self.file);
        if self.lines.is_empty() {
            return fresh.iter().map(line).collect();
        }
        let mut lines = self.lines.clone();
        if holds_nothing(&lines) {
            let blank_last = lines.last().is_some_and(|last| last.text.trim().is_empty());
            let header = if blank_last { &fresh[2..] } else { &fresh[1..] };
            lines.extend(header.iter().map(line));
        }
        lines
    }

    /// The file as Hexpick writes it, UTF-8 with CRLF line ends, against
    /// `baseline`, the bytes last read or written.
    pub(super) fn snapshot(&self, baseline: Option<Vec<u8>>, revision: u64) -> SaveSnapshot {
        let lines: Vec<String> = self.lines_to_write().into_iter().map(|line| line.text).collect();
        let mut bytes = Vec::new();
        for line in &lines {
            bytes.extend_from_slice(line.as_bytes());
            bytes.extend_from_slice(b"\r\n");
        }
        SaveSnapshot {
            revision,
            bytes,
            lines,
            baseline,
            pins: Vec::new(),
        }
    }
}

/// Whether `lines` hold no section and no key: only blank lines and
/// comments, or nothing at all.
fn holds_nothing(lines: &[DecodedLine]) -> bool {
    lines
        .iter()
        .all(|line| matches!(classify_line(&line.text), LineKind::Blank | LineKind::Comment))
}

/// What keeps a file with a section or a key from being saved, by its
/// headers, its own being `own`. A header with no schema is schema 1.
fn header_fault(document: &IniDocument, own: &str) -> Option<HeaderFault> {
    let named = |name: &str| document.spans().iter().any(|span| span.name.eq_ignore_ascii_case(name));
    if named(SECTION_HEXWAY) {
        return Some(HeaderFault::HexwayFile);
    }
    if own.eq_ignore_ascii_case(HEXSNAP_FILE.header) && named(HEXPICK_FILE.header) {
        return Some(HeaderFault::HexpickFile);
    }
    let header = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(own) && span.health != RecordHealth::Duplicate
    });
    let Some(header) = header else {
        return Some(HeaderFault::MissingHeader);
    };
    if header.health == RecordHealth::Faulted {
        return Some(HeaderFault::UnsupportedSchema(UNREADABLE_SCHEMA.to_owned()));
    }
    let schema = document
        .section(own)?
        .entry(KEY_SCHEMA)
        .map(|entry| entry.value.as_str())
        .filter(|value| !value.is_empty())?;
    (schema != SUPPORTED_SCHEMA).then(|| HeaderFault::UnsupportedSchema(schema.to_owned()))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexpickRefused, HexpickStore};
    use crate::config::hexpick::keys::HexpickKey;
    use crate::config::hexpick::side_file::{HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE};
    use crate::config::hexpick::save::save_hexpick_settings;
    use crate::config::hexsnap::{HexsnapKey, folder_operation};
    use crate::config::hexpick::tokens::{CopyFormat, RulerUnit};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::{SaveOutcome, SettingsPaths, StoreSource};
    use crate::config::write_lock::{LockRefused, WriteLock};
    use std::time::SystemTime;

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexpick").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexpick").join("backups")),
        }
    }

    fn store(text: &str) -> HexpickStore {
        HexpickStore::from_bytes(HEXPICK_FILE, Some(text.as_bytes()), &mut Vec::new()).expect("the fixture decodes")
    }

    fn save(paths: &SettingsPaths, store: &HexpickStore, baseline: Option<&[u8]>) -> Result<SaveOutcome, HexpickRefused> {
        save_hexpick_settings(paths, store, baseline, SystemTime::now(), true)
    }

    fn written(paths: &SettingsPaths) -> String {
        std::fs::read_to_string(&paths.settings_file).expect("the file is there")
    }

    #[test]
    fn a_first_save_writes_the_hexpick_header_and_reads_back() {
        let scratch = ScratchDirectory::new("hexpick_store_first");
        let paths = paths(&scratch);
        let edited = HexpickStore::empty(HEXPICK_FILE, StoreSource::Absent)
            .with_operations(&[HexpickKey::CopyFormat.operation("rgb"), HexpickKey::RulerUnit.operation("dip")])
            .expect("applies");
        let outcome = save(&paths, &edited, None).expect("not refused");
        assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{outcome:?}");
        let text = written(&paths);
        assert!(text.contains("[hexpick]\r\nschema = 1\r\n") && !text.contains("[hexway]"), "{text:?}");
        let read = store(&text);
        assert_eq!(read.settings().picker.copy_format, CopyFormat::Rgb);
        assert_eq!(read.settings().ruler.unit, RulerUnit::Dip);
        assert!(read.save_refusal().is_none());
    }

    #[test]
    fn a_file_without_the_hexpick_header_is_read_and_never_saved() {
        let scratch = ScratchDirectory::new("hexpick_store_no_header");
        let paths = paths(&scratch);
        let old = "[picker]\r\ncopy_format = hsl\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let loaded = store(old);
        assert_eq!(loaded.settings().picker.copy_format, CopyFormat::Hsl, "still read");
        let edited = loaded.with_operations(&[HexpickKey::CopyFormat.operation("hex")]).unwrap();
        assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Err(HexpickRefused::MissingHeader)));
        assert_eq!(written(&paths), old);
    }

    #[test]
    fn an_empty_or_comment_only_file_is_new_and_its_save_adds_the_header_below_the_comments() {
        let scratch = ScratchDirectory::new("hexpick_store_new_file");
        let paths = paths(&scratch);
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        for (old, expected) in [
            ("", "; Hexpick settings."),
            ("; mine\r\n\r\n# also mine\r\n", "; mine\r\n\r\n# also mine\r\n\r\n[hexpick]\r\nschema = 1\r\n"),
            ("\r\n\r\n", "\r\n\r\n[hexpick]\r\nschema = 1\r\n"),
            ("; mine\r\n", "; mine\r\n\r\n[hexpick]\r\nschema = 1\r\n"),
        ] {
            std::fs::write(&paths.settings_file, old).unwrap();
            let loaded = store(old);
            assert!(loaded.save_refusal().is_none(), "{old:?}");
            let edited = loaded.with_operations(&[HexpickKey::Zoom.operation("4")]).unwrap();
            let outcome = save(&paths, &edited, Some(old.as_bytes()));
            assert!(matches!(outcome, Ok(SaveOutcome::Saved { .. })), "{old:?}: {outcome:?}");
            let text = written(&paths);
            assert!(text.starts_with(expected), "{old:?}: {text:?}");
            assert!(text.contains("[hexpick]\r\nschema = 1\r\n") && text.ends_with("zoom = 4\r\n"), "{text:?}");
            assert_eq!(store(&text).settings().picker.zoom, 4);
        }
        for old in ["[other]\r\nkey = 1\r\n", "; mine\r\n[other]\r\n", "stray = 1\r\n"] {
            std::fs::write(&paths.settings_file, old).unwrap();
            let edited = store(old).with_operations(&[HexpickKey::Zoom.operation("4")]).unwrap();
            let refused = save(&paths, &edited, Some(old.as_bytes()));
            assert!(matches!(refused, Err(HexpickRefused::MissingHeader)), "{old:?}: {refused:?}");
            assert_eq!(written(&paths), old);
        }
    }

    #[test]
    fn hexway_s_settings_in_hexpick_s_folder_are_never_saved() {
        let scratch = ScratchDirectory::new("hexpick_store_hexway_file");
        let paths = paths(&scratch);
        for old in ["[hexway]\r\nschema = 1\r\n[look]\r\nform = docked\r\n", "[hexpick]\r\n[hexway]\r\nschema = 1\r\n"] {
            std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
            std::fs::write(&paths.settings_file, old).unwrap();
            let edited = store(old).with_operations(&[HexpickKey::Zoom.operation("4")]).unwrap();
            assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Err(HexpickRefused::HexwayFile)), "{old:?}");
            assert_eq!(written(&paths), old);
        }
    }

    #[test]
    fn a_schema_this_build_does_not_write_and_a_failed_load_are_refused() {
        for (text, found) in [("[hexpick]\nschema = 2\n", "2"), ("[hexpick]\nschema = x\n", "x"), ("[hexpick]\nschema 1\n", "unreadable")] {
            assert!(
                matches!(store(text).save_refusal(), Some(HexpickRefused::UnsupportedSchema { found: refused }) if refused == found),
                "{text:?}"
            );
        }
        for text in ["[hexpick]\n", "[hexpick]\nschema = 1\n", "; mine\n[hexpick]\nschema = 1\n[picker]\nzoom = 4\n"] {
            assert!(store(text).save_refusal().is_none(), "{text:?}");
        }
        let damaged = HexpickStore::from_bytes(HEXPICK_FILE, Some(b"[hexpick]\n# caf\xE9\n"), &mut Vec::new()).unwrap();
        assert!(matches!(damaged.save_refusal(), Some(HexpickRefused::UndecodableLines { line: 2 })));
        let failed = HexpickStore::empty(HEXPICK_FILE, StoreSource::FailedToLoad);
        assert!(matches!(failed.save_refusal(), Some(HexpickRefused::FailedToLoad)));
        let unavailable = HexpickStore::empty(HEXPICK_FILE, StoreSource::Unavailable);
        assert!(matches!(unavailable.save_refusal(), Some(HexpickRefused::NoSettingsPath)));
    }

    #[test]
    fn an_edit_keeps_every_other_line_and_a_changed_file_is_not_written() {
        let scratch = ScratchDirectory::new("hexpick_store_edit");
        let paths = paths(&scratch);
        let old = "; my picker\r\n[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 4\r\nmystery = 1\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let edited = store(old).with_operations(&[HexpickKey::Zoom.operation("12")]).unwrap();
        assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Ok(SaveOutcome::Saved { .. })));
        assert_eq!(written(&paths), old.replace("zoom = 4", "zoom = 12"));
        let stale = save(&paths, &edited, Some(old.as_bytes()));
        assert!(matches!(stale, Ok(SaveOutcome::ChangedOnDisk { .. })), "{stale:?}");
    }

    #[test]
    fn the_store_reads_the_favourites_beside_the_keys() {
        let read = store("[hexpick]\nschema = 1\n[palette.f]\n[swatch.f.a]\ncolor = #F28C28\n[picker]\nzoom = 4\n");
        let colours: Vec<String> =
            read.palettes()[0].swatches.iter().map(|swatch| swatch.colour.canonical_text()).collect();
        assert_eq!(colours, ["#F28C28"]);
        assert_eq!(read.settings().picker.zoom, 4);
    }

    #[test]
    fn a_held_lock_refuses_the_save_and_leaves_the_file_alone() {
        let scratch = ScratchDirectory::new("hexpick_store_locked");
        let paths = paths(&scratch);
        let edited = HexpickStore::empty(HEXPICK_FILE, StoreSource::Absent)
            .with_operations(&[HexpickKey::Snap.operation("false")])
            .unwrap();
        let held = WriteLock::take(&paths.settings_file).expect("taken");
        let refused = save(&paths, &edited, None);
        assert!(matches!(refused, Err(HexpickRefused::Locked(LockRefused::Held))), "{refused:?}");
        assert!(!paths.settings_file.exists());
        drop(held);
        assert!(matches!(save(&paths, &edited, None), Ok(SaveOutcome::Saved { .. })));
    }

    #[test]
    fn keeping_text_is_saved_under_history_in_hexsnap_s_file_and_reads_back() {
        let off = HexpickStore::empty(HEXSNAP_FILE, StoreSource::Absent);
        assert!(!off.snap_settings().keep_text, "off until it is turned on");
        let on = off.with_operations(&[HexsnapKey::KeepText.operation("true")]).unwrap();
        let text: String = on.snapshot(None, 0).lines.join("\n");
        assert!(text.contains("[history]\nkeep_text = true"), "{text}");
        assert!(on.snap_settings().keep_text);
        let read = HexpickStore::from_bytes(HEXSNAP_FILE, Some(text.as_bytes()), &mut Vec::new()).unwrap();
        assert!(read.snap_settings().keep_text, "read back from the saved file");
        let odd = b"[hexsnap]\nschema = 1\n[history]\nkeep_text = maybe\n";
        let unknown = HexpickStore::from_bytes(HEXSNAP_FILE, Some(odd), &mut Vec::new()).unwrap();
        assert!(!unknown.snap_settings().keep_text, "a value that is no switch reads off");
        let off_again = on.with_operations(&[HexsnapKey::KeepText.operation("false")]).unwrap();
        assert!(!off_again.snap_settings().keep_text);
    }

    #[test]
    fn a_history_section_with_both_hexway_s_hotkey_and_keep_text_keeps_each_in_hexsnap_s_file() {
        use crate::config::diagnostic::DiagnosticKind;
        let text = b"[hexsnap]\nschema = 1\n[history]\nhotkey = ctrl+shift+h\nkeep_text = true\n";
        let mut diagnostics = Vec::new();
        let store = HexpickStore::from_bytes(HEXSNAP_FILE, Some(text), &mut diagnostics).unwrap();
        assert!(store.snap_settings().keep_text, "its own key reads");
        let foreign: Vec<&str> = diagnostics
            .iter()
            .filter_map(|found| match &found.kind {
                DiagnosticKind::UnknownKey { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(foreign, ["hotkey"], "the other file's key is reported, once: {diagnostics:?}");
        let off = store.with_operations(&[HexsnapKey::KeepText.operation("false")]).unwrap();
        let saved: String = off.snapshot(None, 0).lines.join("\n");
        assert_eq!(saved.matches("[history]").count(), 1, "one section: {saved}");
        assert!(saved.contains("keep_text = false") && !saved.contains("keep_text = true"), "{saved}");
        assert!(saved.contains("hotkey = ctrl+shift+h"), "the foreign key is neither dropped nor changed: {saved}");
        assert_eq!(saved.matches("hotkey").count(), 1, "nor duplicated: {saved}");
        assert!(!off.snap_settings().keep_text);
    }

    #[test]
    fn hexsnap_s_file_reads_its_own_keys_and_is_saved_only_under_its_own_header() {
        let fresh = HexpickStore::empty(HEXSNAP_FILE, StoreSource::Absent)
            .with_operations(&[HexsnapKey::Save.operation("false"), HexsnapKey::PrintScreen.operation("true")])
            .unwrap();
        let text: String = fresh.snapshot(None, 0).lines.join("\n");
        assert!(text.starts_with("; Hexsnap settings.") && text.contains("[hexsnap]\nschema = 1"), "{text}");
        assert!(!text.contains("[hexpick]") && !text.contains("[hexway]") && !text.contains("folder"), "{text}");
        assert!(!fresh.snap_settings().capture.save && fresh.snap_settings().capture.print_screen);
        assert_eq!(fresh.settings(), &crate::config::HexpickSettings::default(), "no picker or ruler key moved");
        assert!(fresh.save_refusal().is_none());
        let read = |old: &str| HexpickStore::from_bytes(HEXSNAP_FILE, Some(old.as_bytes()), &mut Vec::new()).unwrap();
        assert!(matches!(read("[hexway]\nschema = 1\n").save_refusal(), Some(HexpickRefused::HexwayFile)));
        assert!(matches!(read("[hexsnap]\n[hexpick]\nschema = 1\n").save_refusal(), Some(HexpickRefused::HexpickFile)));
        assert!(matches!(read("[capture]\nsave = false\n").save_refusal(), Some(HexpickRefused::MissingHeader)));
        assert!(!read("[capture]\nsave = false\n").snap_settings().capture.save, "still read");
        assert!(read("[hexsnap]\nschema = 1\n[capture]\nsave = no\n").save_refusal().is_none());
        let chosen = read("[hexsnap]\n").with_operations(&[folder_operation(Some(r"%USERPROFILE%\Shots"))]).unwrap();
        assert_eq!(chosen.snap_settings().save_folder.as_deref(), Some(r"%USERPROFILE%\Shots"));
        let cleared = chosen.with_operations(&[folder_operation(None)]).unwrap();
        assert_eq!(cleared.snap_settings().save_folder, None);
        // Hexpick's own file does not read Hexsnap's sections as its keys.
        let hexpick = HexpickStore::from_bytes(HEXPICK_FILE, Some(b"[hexpick]\n[capture]\nsave = no\n"), &mut Vec::new()).unwrap();
        assert!(hexpick.snap_settings().capture.save, "the defaults for another file");
    }

    #[test]
    fn hexspan_s_file_is_headed_its_own_way_and_never_saves_over_hexpick_s() {
        let fresh = HexpickStore::empty(HEXSPAN_FILE, StoreSource::Absent)
            .with_operations(&[HexpickKey::RulerUnit.operation("dip")])
            .unwrap();
        let text: String = fresh.snapshot(None, 0).lines.join("\n");
        assert!(text.starts_with("; Hexspan settings.") && text.contains("[hexspan]\nschema = 1"), "{text}");
        assert!(!text.contains("[hexpick]"));
        let hexpick = HexpickStore::from_bytes(HEXSPAN_FILE, Some(b"[hexpick]\nschema = 1\n"), &mut Vec::new()).unwrap();
        assert!(matches!(hexpick.save_refusal(), Some(HexpickRefused::MissingHeader)), "another module's file");
        let own = HexpickStore::from_bytes(HEXSPAN_FILE, Some(b"[hexspan]\nschema = 1\n[ruler]\nunit = dip\n"), &mut Vec::new());
        let own = own.unwrap();
        assert!(own.save_refusal().is_none() && own.settings().ruler.unit == RulerUnit::Dip);
    }
}
