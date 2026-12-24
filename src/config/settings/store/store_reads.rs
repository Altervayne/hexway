//! What the `settings.ini` store reports of the file it holds: its source, what
//! it says of the look, Start, the pins, the tray icons, the screens, the bars
//! and the hives, the schema it declares, the lines that did not decode, and
//! the file as Hexway writes it.

// -- Crate Imports --
use super::{SettingsStore, StoreSource};
use crate::config::hives::HiveRecord;
use crate::config::look::LookLayer;
use crate::config::ring::RingRecords;
use crate::config::screens::{BarRecord, ScreenRecord};
use crate::config::start::StartRecords;
use crate::config::tray::TrayIconRecord;
use crate::config::windows::PinRecord;

impl SettingsStore {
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

    /// The quick ring's items.
    pub fn ring(&self) -> &RingRecords {
        &self.ring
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

    /// Whether the file holds nothing but blank lines.
    pub fn is_blank(&self) -> bool {
        self.lines.iter().all(|line| line.text.trim().is_empty())
    }
}
