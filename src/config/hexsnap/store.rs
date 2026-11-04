//! Hexsnap's `settings.ini` store: the file kept as its decoded lines, with
//! the settings read from them. Edits are the shipped store operations on
//! those lines, so every line Hexsnap does not edit goes back as it was
//! read. The file's header names its product: a file without `[hexsnap]` may
//! be anyone's and is read but never saved, and a file that carries
//! `[hexway]` or `[hexpick]` is another program's and is never saved here. A
//! file with no section and no key is new: its first save adds the header
//! below its comments. A save holds the writer lock from the check of the
//! file on disk to the rename.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::keys::{HexsnapSettings, KEY_SCHEMA, SECTION_HEXSNAP, read_settings};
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

/// The headers of the other programs' `settings.ini` files.
const SECTION_HEXWAY: &str = "hexway";
const SECTION_HEXPICK: &str = "hexpick";
// The only schema this build writes.
const SUPPORTED_SCHEMA: &str = "1";
// What a faulted `[hexsnap]` reports as its schema.
const UNREADABLE_SCHEMA: &str = "unreadable";

const FRESH_FILE_LINES: [&str; 4] = [
    "; Hexsnap settings. Hexsnap saves changes made in the app here, and keeps your own edits and comments.",
    "",
    "[hexsnap]",
    "schema = 1",
];

// ############
// # Refusals #
// ############

/// Why a save is not attempted. The file on disk was not touched.
#[derive(Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reports why a save was refused yet"))]
pub enum HexsnapRefused {
    FailedToLoad,
    NoSettingsPath,
    UndecodableLines { line: usize },
    /// The file has no `[hexsnap]` header, so it may be another program's.
    NotHexsnapFile,
    /// The file carries `[hexway]`: Hexway's settings in Hexsnap's folder.
    HexwayFile,
    /// The file carries `[hexpick]`: Hexpick's settings in Hexsnap's folder.
    HexpickFile,
    UnsupportedSchema { found: String },
    /// Another writer holds the lock, or it could not be taken.
    Locked(LockRefused),
}

/// What the header says of a file that may not be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HeaderFault {
    NotHexsnapFile,
    HexwayFile,
    HexpickFile,
    UnsupportedSchema(String),
}

// #########
// # Store #
// #########

/// The lines of Hexsnap's `settings.ini` and what they say.
#[derive(Clone, Debug)]
pub struct HexsnapStore {
    source: StoreSource,
    encoding: TextEncoding,
    lines: Vec<DecodedLine>,
    settings: HexsnapSettings,
    header_fault: Option<HeaderFault>,
}

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app edits or saves Hexsnap's file yet"))]
impl HexsnapStore {
    /// An empty store of a source that carries no lines.
    pub fn empty(source: StoreSource) -> HexsnapStore {
        HexsnapStore::from_lines(source, TextEncoding::Utf8, Vec::new(), &mut Vec::new())
    }

    /// A store from the file's bytes, or from no file.
    pub(in crate::config) fn from_bytes(
        bytes: Option<&[u8]>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<HexsnapStore, UndecodableFile> {
        let Some(bytes) = bytes else {
            return Ok(HexsnapStore::empty(StoreSource::Absent));
        };
        let DecodedText { encoding, lines } = decode(bytes)?;
        Ok(HexsnapStore::from_lines(StoreSource::Loaded, encoding, lines, diagnostics))
    }

    fn from_lines(
        source: StoreSource,
        encoding: TextEncoding,
        lines: Vec<DecodedLine>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> HexsnapStore {
        let fresh = holds_nothing(&lines);
        let text = DecodedText { encoding, lines };
        let document = parse(&text, diagnostics);
        let settings = read_settings(&document, diagnostics);
        HexsnapStore {
            source,
            encoding: text.encoding,
            lines: text.lines,
            settings,
            header_fault: if fresh { None } else { header_fault(&document) },
        }
    }

    pub fn source(&self) -> StoreSource {
        self.source
    }

    /// Every setting, defaults filled in.
    pub fn settings(&self) -> &HexsnapSettings {
        &self.settings
    }

    /// A copy of this store with `operations` applied in order, all of them
    /// or none. A store with no file starts from the lines of a fresh file.
    pub fn with_operations(&self, operations: &[StoreOperation]) -> Result<HexsnapStore, EditRefused> {
        let mut editor = LineEditor::new(self.encoding, self.lines_to_write());
        for operation in operations {
            editor.apply(operation)?;
        }
        let lines = editor.into_lines();
        Ok(HexsnapStore::from_lines(self.source, self.encoding, lines, &mut Vec::new()))
    }

    /// Why this store may not be saved; `None` when it may.
    pub fn save_refusal(&self) -> Option<HexsnapRefused> {
        match self.source {
            StoreSource::FailedToLoad => return Some(HexsnapRefused::FailedToLoad),
            StoreSource::Unavailable => return Some(HexsnapRefused::NoSettingsPath),
            StoreSource::Absent | StoreSource::Loaded => {}
        }
        if let Some(index) = self.lines.iter().position(|line| !line.is_valid()) {
            return Some(HexsnapRefused::UndecodableLines { line: index + 1 });
        }
        self.header_fault.clone().map(|fault| match fault {
            HeaderFault::NotHexsnapFile => HexsnapRefused::NotHexsnapFile,
            HeaderFault::HexwayFile => HexsnapRefused::HexwayFile,
            HeaderFault::HexpickFile => HexsnapRefused::HexpickFile,
            HeaderFault::UnsupportedSchema(found) => HexsnapRefused::UnsupportedSchema { found },
        })
    }

    /// The lines a save starts from: a new file's gain the header, after
    /// the comments it already holds.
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

    /// The file as Hexsnap writes it, UTF-8 with CRLF line ends, against
    /// `baseline`, the bytes last read or written.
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
/// headers. A `[hexsnap]` with no schema is schema 1.
fn header_fault(document: &IniDocument) -> Option<HeaderFault> {
    let named = |name: &str| document.spans().iter().any(|span| span.name.eq_ignore_ascii_case(name));
    if named(SECTION_HEXWAY) {
        return Some(HeaderFault::HexwayFile);
    }
    if named(SECTION_HEXPICK) {
        return Some(HeaderFault::HexpickFile);
    }
    let header = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(SECTION_HEXSNAP) && span.health != RecordHealth::Duplicate
    });
    let Some(header) = header else {
        return Some(HeaderFault::NotHexsnapFile);
    };
    if header.health == RecordHealth::Faulted {
        return Some(HeaderFault::UnsupportedSchema(UNREADABLE_SCHEMA.to_owned()));
    }
    let schema = document
        .section(SECTION_HEXSNAP)?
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
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app saves Hexsnap's file yet"))]
pub fn save_hexsnap_settings(
    paths: &SettingsPaths,
    store: &HexsnapStore,
    baseline: Option<&[u8]>,
    now: SystemTime,
    first_save_of_session: bool,
) -> Result<SaveOutcome, HexsnapRefused> {
    if let Some(refused) = store.save_refusal() {
        return Err(refused);
    }
    let snapshot = store.snapshot(baseline.map(<[u8]>::to_vec));
    let _lock = WriteLock::take(&paths.settings_file).map_err(HexsnapRefused::Locked)?;
    Ok(save_snapshot(paths, &snapshot, now, first_save_of_session))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexsnapRefused, HexsnapStore, save_hexsnap_settings};
    use crate::config::hexsnap::keys::{HexsnapKey, folder_operation};
    use crate::config::hexsnap::tokens::SnipOpens;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::{SaveOutcome, SettingsPaths, StoreSource};
    use crate::config::write_lock::{LockRefused, WriteLock};
    use std::time::SystemTime;

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexsnap").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexsnap").join("backups")),
        }
    }

    fn store(text: &str) -> HexsnapStore {
        HexsnapStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("the fixture decodes")
    }

    fn save(paths: &SettingsPaths, store: &HexsnapStore, baseline: Option<&[u8]>) -> Result<SaveOutcome, HexsnapRefused> {
        save_hexsnap_settings(paths, store, baseline, SystemTime::now(), true)
    }

    fn written(paths: &SettingsPaths) -> String {
        std::fs::read_to_string(&paths.settings_file).expect("the file is there")
    }

    #[test]
    fn a_first_save_writes_the_hexsnap_header_and_reads_back() {
        let scratch = ScratchDirectory::new("hexsnap_store_first");
        let paths = paths(&scratch);
        let edited = HexsnapStore::empty(StoreSource::Absent)
            .with_operations(&[HexsnapKey::SnipOpens.operation("windows"), HexsnapKey::Save.operation("false")])
            .expect("applies");
        let outcome = save(&paths, &edited, None).expect("not refused");
        assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{outcome:?}");
        let text = written(&paths);
        assert!(text.contains("[hexsnap]\r\nschema = 1\r\n") && !text.contains("[hexway]"), "{text:?}");
        assert!(!text.contains("folder"), "an absent folder is never written: {text:?}");
        let read = store(&text);
        assert_eq!(read.settings().capture.snip_opens, SnipOpens::Windows);
        assert!(!read.settings().capture.save);
        assert!(read.save_refusal().is_none());
    }

    #[test]
    fn a_file_without_the_hexsnap_header_is_read_and_never_saved() {
        let scratch = ScratchDirectory::new("hexsnap_store_no_header");
        let paths = paths(&scratch);
        let old = "[capture]\r\nsave = false\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let loaded = store(old);
        assert!(!loaded.settings().capture.save, "still read");
        let edited = loaded.with_operations(&[HexsnapKey::Save.operation("true")]).unwrap();
        assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Err(HexsnapRefused::NotHexsnapFile)));
        assert_eq!(written(&paths), old);
    }

    #[test]
    fn an_empty_or_comment_only_file_is_new_and_its_save_adds_the_header_below_the_comments() {
        let scratch = ScratchDirectory::new("hexsnap_store_new_file");
        let paths = paths(&scratch);
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        for (old, expected) in [
            ("", "; Hexsnap settings."),
            ("; mine\r\n\r\n# also mine\r\n", "; mine\r\n\r\n# also mine\r\n\r\n[hexsnap]\r\nschema = 1\r\n"),
            ("\r\n\r\n", "\r\n\r\n[hexsnap]\r\nschema = 1\r\n"),
            ("; mine\r\n", "; mine\r\n\r\n[hexsnap]\r\nschema = 1\r\n"),
        ] {
            std::fs::write(&paths.settings_file, old).unwrap();
            let loaded = store(old);
            assert!(loaded.save_refusal().is_none(), "{old:?}");
            let edited = loaded.with_operations(&[HexsnapKey::Save.operation("false")]).unwrap();
            let outcome = save(&paths, &edited, Some(old.as_bytes()));
            assert!(matches!(outcome, Ok(SaveOutcome::Saved { .. })), "{old:?}: {outcome:?}");
            let text = written(&paths);
            assert!(text.starts_with(expected), "{old:?}: {text:?}");
            assert!(text.contains("[hexsnap]\r\nschema = 1\r\n") && text.ends_with("save = false\r\n"), "{text:?}");
            assert!(!store(&text).settings().capture.save);
        }
        for old in ["[other]\r\nkey = 1\r\n", "; mine\r\n[other]\r\n", "stray = 1\r\n"] {
            std::fs::write(&paths.settings_file, old).unwrap();
            let edited = store(old).with_operations(&[HexsnapKey::Save.operation("false")]).unwrap();
            let refused = save(&paths, &edited, Some(old.as_bytes()));
            assert!(matches!(refused, Err(HexsnapRefused::NotHexsnapFile)), "{old:?}: {refused:?}");
            assert_eq!(written(&paths), old);
        }
    }

    #[test]
    fn another_product_s_settings_in_hexsnap_s_folder_are_never_saved() {
        let scratch = ScratchDirectory::new("hexsnap_store_other_product");
        let paths = paths(&scratch);
        let hexway = "[hexway]\r\nschema = 1\r\n[look]\r\nform = docked\r\n";
        let hexway_beside = "[hexsnap]\r\n[hexway]\r\nschema = 1\r\n";
        let hexpick = "[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 4\r\n";
        let hexpick_beside = "[hexsnap]\r\nschema = 1\r\n[hexpick]\r\nschema = 1\r\n";
        for (old, is_hexway) in [(hexway, true), (hexway_beside, true), (hexpick, false), (hexpick_beside, false)] {
            std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
            std::fs::write(&paths.settings_file, old).unwrap();
            let edited = store(old).with_operations(&[HexsnapKey::Save.operation("false")]).unwrap();
            let refused = save(&paths, &edited, Some(old.as_bytes()));
            if is_hexway {
                assert!(matches!(refused, Err(HexsnapRefused::HexwayFile)), "{old:?}: {refused:?}");
            } else {
                assert!(matches!(refused, Err(HexsnapRefused::HexpickFile)), "{old:?}: {refused:?}");
            }
            assert_eq!(written(&paths), old);
        }
    }

    #[test]
    fn a_schema_this_build_does_not_write_and_a_failed_load_are_refused() {
        for (text, found) in [("[hexsnap]\nschema = 2\n", "2"), ("[hexsnap]\nschema = x\n", "x"), ("[hexsnap]\nschema 1\n", "unreadable")] {
            assert!(
                matches!(store(text).save_refusal(), Some(HexsnapRefused::UnsupportedSchema { found: refused }) if refused == found),
                "{text:?}"
            );
        }
        for text in ["[hexsnap]\n", "[hexsnap]\nschema = 1\n", "; mine\n[hexsnap]\nschema = 1\n[capture]\nsave = false\n"] {
            assert!(store(text).save_refusal().is_none(), "{text:?}");
        }
        let damaged = HexsnapStore::from_bytes(Some(b"[hexsnap]\n# caf\xE9\n"), &mut Vec::new()).unwrap();
        assert!(matches!(damaged.save_refusal(), Some(HexsnapRefused::UndecodableLines { line: 2 })));
        let failed = HexsnapStore::empty(StoreSource::FailedToLoad);
        assert!(matches!(failed.save_refusal(), Some(HexsnapRefused::FailedToLoad)));
        let unavailable = HexsnapStore::empty(StoreSource::Unavailable);
        assert!(matches!(unavailable.save_refusal(), Some(HexsnapRefused::NoSettingsPath)));
    }

    #[test]
    fn an_edit_keeps_every_other_line_and_a_changed_file_is_not_written() {
        let scratch = ScratchDirectory::new("hexsnap_store_edit");
        let paths = paths(&scratch);
        let old = "; my snaps\r\n[hexsnap]\r\nschema = 1\r\n[capture]\r\nsave = true\r\nmystery = 1\r\n";
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, old).unwrap();
        let edited = store(old).with_operations(&[HexsnapKey::Save.operation("false")]).unwrap();
        assert!(matches!(save(&paths, &edited, Some(old.as_bytes())), Ok(SaveOutcome::Saved { .. })));
        assert_eq!(written(&paths), old.replace("save = true", "save = false"));
        let stale = save(&paths, &edited, Some(old.as_bytes()));
        assert!(matches!(stale, Ok(SaveOutcome::ChangedOnDisk { .. })), "{stale:?}");
    }

    #[test]
    fn a_chosen_folder_is_written_as_typed_and_clearing_it_removes_the_key() {
        let old = "[hexsnap]\r\nschema = 1\r\n";
        let chosen = store(old).with_operations(&[folder_operation(Some(r"%USERPROFILE%\Shots"))]).unwrap();
        assert_eq!(chosen.settings().save_folder.as_deref(), Some(r"%USERPROFILE%\Shots"));
        let cleared = chosen.with_operations(&[folder_operation(None)]).unwrap();
        assert_eq!(cleared.settings().save_folder, None);
        let scratch = ScratchDirectory::new("hexsnap_store_folder");
        let paths = paths(&scratch);
        let outcome = save(&paths, &cleared, None).expect("not refused");
        assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{outcome:?}");
        assert!(!written(&paths).contains("folder"));
    }

    #[test]
    fn a_held_lock_refuses_the_save_and_leaves_the_file_alone() {
        let scratch = ScratchDirectory::new("hexsnap_store_locked");
        let paths = paths(&scratch);
        let edited = HexsnapStore::empty(StoreSource::Absent)
            .with_operations(&[HexsnapKey::Save.operation("false")])
            .unwrap();
        let held = WriteLock::take(&paths.settings_file).expect("taken");
        let refused = save(&paths, &edited, None);
        assert!(matches!(refused, Err(HexsnapRefused::Locked(LockRefused::Held))), "{refused:?}");
        assert!(!paths.settings_file.exists());
        drop(held);
        assert!(matches!(save(&paths, &edited, None), Ok(SaveOutcome::Saved { .. })));
    }
}
