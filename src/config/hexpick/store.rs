//! Hexpick's `settings.ini` store: the file kept as its decoded lines, with
//! the settings and favourites read from them. Edits are the shipped store
//! operations on those lines, so every line Hexpick does not edit goes back
//! as it was read. The file's header names its product: a file without
//! `[hexpick]` may be anyone's and is read but never saved, and a file that
//! carries `[hexway]` is Hexway's and is never saved here. A file with no
//! section and no key is new: its first save adds the header below its
//! comments. A save holds the writer lock from the check of the file on disk
//! to the rename.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::favourites::{Palette, is_favourite_record, read_palettes};
use super::keys::{HexpickSettings, KEY_SCHEMA, SECTION_HEXPICK, read_settings};
use crate::config::decode::{DecodedLine, DecodedText, TextEncoding, UndecodableFile, decode};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, parse};
use crate::config::line_kind::{LineKind, classify_line};
use crate::config::record_span::RecordHealth;
use crate::config::settings::{
    EditRefused, LineEditor, SaveOutcome, SaveSnapshot, SettingsPaths, StoreOperation, StoreSource,
    save_snapshot,
};
use crate::config::write_lock::{LockRefused, WriteLock};

/// The header of Hexway's own `settings.ini`.
const SECTION_HEXWAY: &str = "hexway";
// The only schema this build writes.
const SUPPORTED_SCHEMA: &str = "1";
// What a faulted `[hexpick]` reports as its schema.
const UNREADABLE_SCHEMA: &str = "unreadable";

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
const FRESH_FILE_LINES: [&str; 4] = [
    "; Hexpick settings. Hexpick saves changes made in the app here, and keeps your own edits and comments.",
    "",
    "[hexpick]",
    "schema = 1",
];

// ############
// # Refusals #
// ############

/// Why a save is not attempted. The file on disk was not touched.
#[derive(Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
pub enum HexpickRefused {
    FailedToLoad,
    NoSettingsPath,
    UndecodableLines { line: usize },
    /// The file has no `[hexpick]` header, so it may be another program's.
    NotHexpickFile,
    /// The file carries `[hexway]`: Hexway's settings in Hexpick's folder.
    HexwayFile,
    UnsupportedSchema { found: String },
    /// Another writer holds the lock, or it could not be taken.
    Locked(LockRefused),
}

/// What the header says of a file that may not be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HeaderFault {
    NotHexpickFile,
    HexwayFile,
    UnsupportedSchema(String),
}

// #########
// # Store #
// #########

/// The lines of Hexpick's `settings.ini` and what they say.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "the app reads the settings; nothing saves them or shows the favourites yet"))]
pub struct HexpickStore {
    source: StoreSource,
    encoding: TextEncoding,
    lines: Vec<DecodedLine>,
    settings: HexpickSettings,
    palettes: Vec<Palette>,
    header_fault: Option<HeaderFault>,
}

impl HexpickStore {
    /// An empty store of a source that carries no lines.
    pub fn empty(source: StoreSource) -> HexpickStore {
        HexpickStore::from_lines(source, TextEncoding::Utf8, Vec::new(), &mut Vec::new())
    }

    /// A store from the file's bytes, or from no file.
    pub(in crate::config) fn from_bytes(
        bytes: Option<&[u8]>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<HexpickStore, UndecodableFile> {
        let Some(bytes) = bytes else {
            return Ok(HexpickStore::empty(StoreSource::Absent));
        };
        let DecodedText { encoding, lines } = decode(bytes)?;
        Ok(HexpickStore::from_lines(StoreSource::Loaded, encoding, lines, diagnostics))
    }

    fn from_lines(
        source: StoreSource,
        encoding: TextEncoding,
        lines: Vec<DecodedLine>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> HexpickStore {
        let fresh = holds_nothing(&lines);
        let text = DecodedText { encoding, lines };
        let document = parse(&text, diagnostics);
        let settings = read_settings(&document, is_favourite_record, diagnostics);
        let palettes = read_palettes(&document, diagnostics);
        HexpickStore {
            source,
            encoding: text.encoding,
            lines: text.lines,
            settings,
            palettes,
            header_fault: if fresh { None } else { header_fault(&document) },
        }
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
    pub fn source(&self) -> StoreSource {
        self.source
    }

    /// Every setting, defaults filled in.
    pub fn settings(&self) -> &HexpickSettings {
        &self.settings
    }

    /// The favourites' palettes, in order.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app shows the favourites yet"))]
    pub fn palettes(&self) -> &[Palette] {
        &self.palettes
    }

    /// A copy of this store with `operations` applied in order, all of them
    /// or none. A store with no file starts from the lines of a fresh file.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app edits Hexpick's settings yet"))]
    pub fn with_operations(&self, operations: &[StoreOperation]) -> Result<HexpickStore, EditRefused> {
        let mut editor = LineEditor::new(self.encoding, self.lines_to_write());
        for operation in operations {
            editor.apply(operation)?;
        }
        let lines = editor.into_lines();
        Ok(HexpickStore::from_lines(self.source, self.encoding, lines, &mut Vec::new()))
    }

    /// Why this store may not be saved; `None` when it may.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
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
            HeaderFault::NotHexpickFile => HexpickRefused::NotHexpickFile,
            HeaderFault::HexwayFile => HexpickRefused::HexwayFile,
            HeaderFault::UnsupportedSchema(found) => HexpickRefused::UnsupportedSchema { found },
        })
    }

    /// The lines a save starts from: a new file's gain the header, after
    /// the comments it already holds.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
    fn lines_to_write(&self) -> Vec<DecodedLine> {
        let line = |text: &str| DecodedLine::from_text(text.to_owned());
        if self.lines.is_empty() {
            return FRESH_FILE_LINES.iter().map(|text| line(text)).collect();
        }
        let mut lines = self.lines.clone();
        if holds_nothing(&lines) {
            let blank_last = lines.last().is_some_and(|last| last.text.trim().is_empty());
            let header = if blank_last { &FRESH_FILE_LINES[2..] } else { &FRESH_FILE_LINES[1..] };
            lines.extend(header.iter().map(|text| line(text)));
        }
        lines
    }

    /// The file as Hexpick writes it, UTF-8 with CRLF line ends, against
    /// `baseline`, the bytes last read or written.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
    fn snapshot(&self, baseline: Option<Vec<u8>>) -> SaveSnapshot {
        let lines: Vec<String> = self.lines_to_write().into_iter().map(|line| line.text).collect();
        let mut bytes = Vec::new();
        for line in &lines {
            bytes.extend_from_slice(line.as_bytes());
            bytes.extend_from_slice(b"\r\n");
        }
        SaveSnapshot {
            revision: 0,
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
/// headers. A `[hexpick]` with no schema is schema 1.
fn header_fault(document: &IniDocument) -> Option<HeaderFault> {
    let named = |name: &str| document.spans().iter().any(|span| span.name.eq_ignore_ascii_case(name));
    if named(SECTION_HEXWAY) {
        return Some(HeaderFault::HexwayFile);
    }
    let header = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(SECTION_HEXPICK) && span.health != RecordHealth::Duplicate
    });
    let Some(header) = header else {
        return Some(HeaderFault::NotHexpickFile);
    };
    if header.health == RecordHealth::Faulted {
        return Some(HeaderFault::UnsupportedSchema(UNREADABLE_SCHEMA.to_owned()));
    }
    let schema = document
        .section(SECTION_HEXPICK)?
        .entry(KEY_SCHEMA)
        .map(|entry| entry.value.as_str())
        .filter(|value| !value.is_empty())?;
    (schema != SUPPORTED_SCHEMA).then(|| HeaderFault::UnsupportedSchema(schema.to_owned()))
}

// ##########
// # Saving #
// ##########

/// Save `store` to `paths` through the shipped sequence, keeping a save
/// point of the file it replaces, under the writer lock. `baseline` is the
/// file's bytes as last read or written; `now` stamps the save point.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexpick's settings yet"))]
pub fn save_hexpick_settings(
    paths: &SettingsPaths,
    store: &HexpickStore,
    baseline: Option<&[u8]>,
    now: SystemTime,
    first_save_of_session: bool,
) -> Result<SaveOutcome, HexpickRefused> {
    if let Some(refused) = store.save_refusal() {
        return Err(refused);
    }
    let snapshot = store.snapshot(baseline.map(<[u8]>::to_vec));
    let _lock = WriteLock::take(&paths.settings_file).map_err(HexpickRefused::Locked)?;
    Ok(save_snapshot(paths, &snapshot, now, first_save_of_session))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexpickRefused, HexpickStore, save_hexpick_settings};
    use crate::config::hexpick::keys::HexpickKey;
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
        HexpickStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("the fixture decodes")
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
        let edited = HexpickStore::empty(StoreSource::Absent)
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
        assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Err(HexpickRefused::NotHexpickFile)));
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
            assert!(matches!(refused, Err(HexpickRefused::NotHexpickFile)), "{old:?}: {refused:?}");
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
        let damaged = HexpickStore::from_bytes(Some(b"[hexpick]\n# caf\xE9\n"), &mut Vec::new()).unwrap();
        assert!(matches!(damaged.save_refusal(), Some(HexpickRefused::UndecodableLines { line: 2 })));
        let failed = HexpickStore::empty(StoreSource::FailedToLoad);
        assert!(matches!(failed.save_refusal(), Some(HexpickRefused::FailedToLoad)));
        let unavailable = HexpickStore::empty(StoreSource::Unavailable);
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
        let edited = HexpickStore::empty(StoreSource::Absent)
            .with_operations(&[HexpickKey::Snap.operation("false")])
            .unwrap();
        let held = WriteLock::take(&paths.settings_file).expect("taken");
        let refused = save(&paths, &edited, None);
        assert!(matches!(refused, Err(HexpickRefused::Locked(LockRefused::Held))), "{refused:?}");
        assert!(!paths.settings_file.exists());
        drop(held);
        assert!(matches!(save(&paths, &edited, None), Ok(SaveOutcome::Saved { .. })));
    }
}
