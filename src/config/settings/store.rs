//! The `settings.ini` store: the file kept as its decoded lines, in order, with
//! the typed look view read from them through the shared key table. Each edit
//! parses the lines again; the file is small. Serialising the store is joining its lines, so the typed
//! view is never written and every line Hexway did not edit goes back exactly
//! as it was read. Where the store came from decides whether it may be saved.

// -- Crate Imports --
use super::edit::{EditRefused, FRESH_FILE_LINES};
use super::line_editor::LineEditor;
use super::operation::{Change, StoreOperation};
use super::section_class::SECTION_HEXWAY;
use super::store_view::{KEY_SCHEMA, read_view};
use crate::config::decode::{DecodedLine, DecodedText, TextEncoding, decode};
use crate::config::diagnostic::Diagnostic;
use crate::config::hives::{HiveRecord, read_hives};
use crate::config::ini::{IniDocument, parse};
use crate::config::look::{LookLayer, SettingKey, read_user_presets};
use crate::config::record_span::RecordHealth;
use crate::config::screens::{BarRecord, ScreenRecord, read_bars, read_screens};
use crate::config::start::{StartRecords, read_start_records};
use crate::config::tray::{TrayIconRecord, read_tray_icons};
use crate::config::windows::{PinRecord, read_pins};

// The only schema this build writes.
const SUPPORTED_SCHEMA: &str = "1";

// What a faulted `[hexway]` reports as its schema: the version cannot be read,
// so the file is treated as one this build may not understand.
const UNREADABLE_SCHEMA: &str = "unreadable";

// ##########
// # Source #
// ##########

/// Where the store came from, decided at load. It governs saving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreSource {
    /// No file: the first save creates it.
    Absent,
    /// Read and decoded.
    Loaded,
    /// The file exists but could not be read or decoded, or is over the size
    /// cap. Hexway never writes over it.
    FailedToLoad,
    /// `%APPDATA%` is unset, so there is no file to read or write.
    Unavailable,
}

// #########
// # Store #
// #########

/// The lines of `settings.ini` and what they say.
#[derive(Clone)]
pub struct SettingsStore {
    source: StoreSource,
    encoding: TextEncoding,
    lines: Vec<DecodedLine>,
    look: LookLayer,
    start: StartRecords,
    pins: Vec<PinRecord>,
    tray_icons: Vec<TrayIconRecord>,
    screens: Vec<ScreenRecord>,
    bars: Vec<BarRecord>,
    hives: Vec<HiveRecord>,
    /// The schema the file declares when this build does not support it.
    unsupported_schema: Option<String>,
}

/// A store read from `text`, for the tests of the layers above.
#[cfg(test)]
pub fn store_from_text(text: &str) -> SettingsStore {
    SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("the fixture decodes")
}

impl SettingsStore {
    /// An empty store of a source that carries no lines.
    pub fn empty(source: StoreSource) -> SettingsStore {
        SettingsStore::from_lines(source, TextEncoding::Utf8, Vec::new(), &mut Vec::new())
    }

    /// A store from the file's bytes, or from no file. Bytes that do not decode
    /// make a store that failed to load, reported once by the caller.
    pub(in crate::config) fn from_bytes(
        bytes: Option<&[u8]>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<SettingsStore, crate::config::decode::UndecodableFile> {
        let Some(bytes) = bytes else {
            return Ok(SettingsStore::empty(StoreSource::Absent));
        };
        let DecodedText { encoding, lines } = decode(bytes)?;
        Ok(SettingsStore::from_lines(
            StoreSource::Loaded,
            encoding,
            lines,
            diagnostics,
        ))
    }

    fn from_lines(
        source: StoreSource,
        encoding: TextEncoding,
        lines: Vec<DecodedLine>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> SettingsStore {
        let text = DecodedText { encoding, lines };
        let document = parse(&text, diagnostics);
        let mut look = read_view(&document, source, diagnostics);
        look.user_presets = read_user_presets(&document, diagnostics);
        let start = read_start_records(&document, diagnostics);
        let pins = read_pins(&document, diagnostics);
        let tray_icons = read_tray_icons(&document, diagnostics);
        let screens = read_screens(&document, diagnostics);
        let screen_ids: Vec<String> = screens.iter().map(|screen| screen.id.clone()).collect();
        let bars = read_bars(&document, &screen_ids, diagnostics);
        let hives = read_hives(&document, start.routines(), &screen_ids, diagnostics);
        let unsupported_schema = unsupported_schema(&document);
        SettingsStore {
            source,
            encoding: text.encoding,
            lines: text.lines,
            look,
            start,
            pins,
            tray_icons,
            screens,
            bars,
            hives,
            unsupported_schema,
        }
    }

    pub fn source(&self) -> StoreSource {
        self.source
    }

    /// What the file says about the look.
    pub fn look(&self) -> &LookLayer {
        &self.look
    }

    /// What the file says about Start.
    pub fn start(&self) -> &StartRecords {
        &self.start
    }

    /// The bar pins, in effective order.
    pub fn pins(&self) -> &[PinRecord] {
        &self.pins
    }

    /// Where the person placed tray icons, in file order.
    pub fn tray_icons(&self) -> &[TrayIconRecord] {
        &self.tray_icons
    }

    /// The usable screen records, in file order.
    pub fn screens(&self) -> &[ScreenRecord] {
        &self.screens
    }

    /// The usable bar records, in file order, one per screen.
    pub fn bars(&self) -> &[BarRecord] {
        &self.bars
    }

    /// The hives, in the bar's order.
    pub fn hives(&self) -> &[HiveRecord] {
        &self.hives
    }

    /// The schema the file declares, when this build does not support it.
    pub fn unsupported_schema(&self) -> Option<&str> {
        self.unsupported_schema.as_deref()
    }

    /// The first line that did not decode. Its original bytes are not kept, so
    /// writing its text back would turn damage into data.
    pub fn first_undecodable_line(&self) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| !line.is_valid())
            .map(|index| index + 1)
    }

    /// Whether the first line starts with a byte-order mark left after the one
    /// the decoder strips. Written back, it would read as the file's own mark
    /// and vanish, so the file would not read back as it was written.
    pub fn starts_with_extra_byte_order_mark(&self) -> bool {
        self.lines
            .first()
            .is_some_and(|line| line.text.starts_with('\u{FEFF}'))
    }

    /// The text of every line, in order.
    pub fn line_texts(&self) -> Vec<String> {
        self.lines.iter().map(|line| line.text.clone()).collect()
    }

    /// The file as Hexway writes it: UTF-8 without a byte-order mark, every line
    /// ended by CRLF, the last included.
    pub fn serialise(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for line in &self.lines {
            bytes.extend_from_slice(line.text.as_bytes());
            bytes.extend_from_slice(b"\r\n");
        }
        bytes
    }

    /// A copy of this store with `operations` applied in order, all of them or
    /// none, and what each changed. A store with no file starts from the lines
    /// of a fresh file.
    pub fn with_operations(
        &self,
        operations: &[StoreOperation],
    ) -> Result<(SettingsStore, Vec<Change>), EditRefused> {
        let mut editor = self.editor();
        let mut changes = Vec::new();
        for operation in operations {
            changes.extend(editor.apply(operation)?);
        }
        let lines = editor.into_lines();
        let store = SettingsStore::from_lines(self.source, self.encoding, lines, &mut Vec::new());
        Ok((store, changes))
    }

    /// An editor over a copy of this store's lines; a store with no file
    /// starts from the lines of a fresh file.
    /// The value the file holds for a singleton key as written, under the name that wins.
    pub fn setting_text(&self, key: SettingKey) -> Option<String> {
        let editor = self.editor();
        key.winning_value(|name| editor.value_of(key.section(), name), String::as_str)
    }

    pub(super) fn editor(&self) -> LineEditor {
        let lines = if self.source == StoreSource::Absent && self.lines.is_empty() {
            FRESH_FILE_LINES
                .iter()
                .map(|line| DecodedLine::from_text((*line).to_owned()))
                .collect()
        } else {
            self.lines.clone()
        };
        LineEditor::new(self.encoding, lines)
    }

    /// The keys of every intact live record `wanted` picks by name, in file
    /// order, keys in lower case and values as written: what the editors
    /// read before they set or remove a key.
    pub fn record_keys(&self, wanted: &dyn Fn(&str) -> bool) -> Vec<(String, Vec<(String, String)>)> {
        let editor = self.editor();
        editor
            .live_names()
            .into_iter()
            .filter(|name| wanted(name))
            .filter_map(|name| {
                let keys = editor.entries_of(&name)?;
                Some((name.to_ascii_lowercase(), keys))
            })
            .collect()
    }

    /// A store with no file as the fresh file it would be written as; `None`
    /// for a store that has a file or lines.
    pub(super) fn as_fresh_file(&self) -> Option<SettingsStore> {
        if self.source != StoreSource::Absent || !self.lines.is_empty() {
            return None;
        }
        let lines = self.editor().into_lines();
        Some(SettingsStore::from_lines(self.source, self.encoding, lines, &mut Vec::new()))
    }

    /// Whether the file holds nothing but blank lines.
    pub fn is_blank(&self) -> bool {
        self.lines.iter().all(|line| line.text.trim().is_empty())
    }
}

/// The schema the file declares when it is not one this build writes. A file
/// with no `[hexway]` or no `schema` is schema 1.
fn unsupported_schema(document: &IniDocument) -> Option<String> {
    let span = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(SECTION_HEXWAY) && span.health != RecordHealth::Duplicate
    })?;
    if span.health == RecordHealth::Faulted {
        return Some(UNREADABLE_SCHEMA.to_owned());
    }
    let schema = document
        .section(SECTION_HEXWAY)?
        .entry(KEY_SCHEMA)
        .map(|entry| entry.value.as_str())
        .filter(|value| !value.is_empty())?;
    (schema != SUPPORTED_SCHEMA).then(|| schema.to_owned())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SUPPORTED_SCHEMA, SettingsStore, StoreSource};
    use crate::config::SETTINGS_SCHEMA;
    use crate::config::decode::decode;
    use crate::config::look::{BarForm, LookPreset};
    use crate::config::settings::typed_edit::Edit;

    fn store(bytes: &[u8]) -> SettingsStore {
        SettingsStore::from_bytes(Some(bytes), &mut Vec::new()).expect("the fixture decodes")
    }

    fn utf16(prefix: [u8; 2], text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        prefix
            .into_iter()
            .chain(text.encode_utf16().flat_map(to_bytes))
            .collect()
    }

    #[test]
    fn the_schema_the_install_record_names_is_the_one_this_build_writes() {
        assert_eq!(SETTINGS_SCHEMA.to_string(), SUPPORTED_SCHEMA);
    }

    #[test]
    fn the_serialised_store_reads_back_as_the_decoded_input_lines() {
        let text = "; a comment\r\nstray = before any header\r\n\r\n[look]\r\nform = islands\r\n\
                    thickness = 300\r\nform = docked\r\nmystery = 1\r\n[x]\r\ny = 2\r\n\
                    [colors]\r\nbroken line\r\n[look\r\n[look]\r\npreset = mono\r\n";
        let fixtures: Vec<Vec<u8>> = vec![
            text.as_bytes().to_vec(),
            text.replace("\r\n", "\n").into_bytes(),
            text.replace("\r\n", "\r").into_bytes(),
            [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            utf16([0xFF, 0xFE], text, u16::to_le_bytes),
            utf16([0xFE, 0xFF], text, u16::to_be_bytes),
        ];
        for bytes in fixtures {
            let decoded: Vec<String> = decode(&bytes)
                .unwrap()
                .lines
                .into_iter()
                .map(|line| line.text)
                .collect();
            let written = store(&bytes).serialise();
            assert!(!written.starts_with(&[0xEF, 0xBB, 0xBF]));
            assert!(written.ends_with(b"\r\n"));
            let read_back: Vec<String> = decode(&written)
                .unwrap()
                .lines
                .into_iter()
                .map(|line| line.text)
                .collect();
            assert_eq!(read_back, decoded);
        }
    }

    #[test]
    fn the_view_reads_intact_singletons_and_keeps_the_written_thickness() {
        let read = store(b"[look]\nform = islands\nthickness = 300\n[colors]\naccent = ion\n");
        assert_eq!(read.look().form, Some(BarForm::Islands));
        assert_eq!(read.look().thickness_logical_pixels, Some(300.0));
        assert!(read.look().accent.is_some());
        let faulted = store(b"[look]\nform = islands\nbroken\n");
        assert_eq!(faulted.look().form, None);
    }

    #[test]
    fn a_schema_this_build_does_not_write_is_reported_and_absent_is_one() {
        for (text, expected) in [
            ("", None),
            ("[look]\nform = docked\n", None),
            ("[hexway]\n", None),
            ("[hexway]\nschema = 1\n", None),
            ("[hexway]\nschema = 2\n", Some("2")),
            ("[hexway]\nschema = 0\n", Some("0")),
            ("[hexway]\nschema = x\n", Some("x")),
            ("[hexway]\nschema 1\n", Some("unreadable")),
        ] {
            assert_eq!(
                store(text.as_bytes()).unsupported_schema(),
                expected,
                "{text:?}"
            );
        }
    }

    #[test]
    fn an_undecodable_line_is_found() {
        let damaged = store(b"[look]\nform = isl\xE9nds\n");
        assert_eq!(damaged.first_undecodable_line(), Some(2));
        assert_eq!(store(b"# caf\xE9\n").first_undecodable_line(), Some(1));
        assert_eq!(store(b"[look]\n").first_undecodable_line(), None);
    }

    #[test]
    fn a_fresh_store_gets_the_header_and_an_existing_file_without_one_does_not() {
        let fresh = SettingsStore::empty(StoreSource::Absent)
            .with_operations(&[Edit::Preset(LookPreset::Bridge).operation()])
            .unwrap()
            .0;
        let lines = fresh.line_texts();
        assert!(lines[0].starts_with("; Hexway settings."));
        assert!(lines.contains(&"[hexway]".to_owned()));
        assert!(lines.ends_with(&[
            "".to_owned(),
            "[look]".to_owned(),
            "preset = bridge".to_owned()
        ]));
        assert_eq!(fresh.look().preset, Some(LookPreset::Bridge));

        let existing = store(b"[look]\nform = docked\n")
            .with_operations(&[Edit::Preset(LookPreset::Mono).operation()])
            .unwrap()
            .0;
        assert_eq!(
            existing.line_texts(),
            ["[look]", "form = docked", "preset = mono"]
        );
    }
}
