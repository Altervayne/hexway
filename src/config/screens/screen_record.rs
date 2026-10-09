//! `[screen.<id>]` records: what a screen was when a capture first needed it,
//! as clues to find it again (the monitor's device interface path, its EDID
//! maker, product and serials, its position beside the main screen) and a
//! name to show. Written once by a capture, never refreshed or removed by
//! Hexway. A clue that cannot be read is reported and left out; a record with
//! neither a device path nor a product can never match and is not used.

// -- Crate Imports --
use super::screen_match::ScreenPosition;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::{StartProblem, StartRecordSink, is_record_id, report_record_keys};
use crate::config::values::{non_empty_value, read_value};

/// The keys a screen record knows.
const SCREEN_KEYS: [&str; 7] = [
    "device_path",
    "edid_manufacturer",
    "edid_product",
    "edid_serial_number",
    "edid_serial_text",
    "name",
    "position",
];

/// What a clue that cannot be read leaves.
const CLUE_IGNORED: &str = "no such clue";

/// One usable screen record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenRecord {
    /// The id in lower case.
    pub id: String,
    pub device_path: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial_number: Option<u32>,
    pub serial_text: Option<String>,
    pub name: Option<String>,
    pub position: Option<ScreenPosition>,
}

/// Every usable screen record, in file order.
pub(in crate::config) fn read_screens(
    document: &IniDocument,
    diagnostics: &mut Vec<crate::config::diagnostic::Diagnostic>,
) -> Vec<ScreenRecord> {
    let mut sink = StartRecordSink { diagnostics };
    document
        .sections()
        .iter()
        .filter(|section| record_class_of(&section.name) == Some(RecordClass::Screen))
        .filter_map(|section| read_screen(section, &mut sink))
        .collect()
}

fn read_screen(section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<ScreenRecord> {
    report_record_keys(section, &SCREEN_KEYS, sink);
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    let diagnostics = &mut *sink.diagnostics;
    let manufacturer = read_value(
        section,
        "edid_manufacturer",
        |value| {
            (value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_uppercase()))
                .then(|| value.to_owned())
                .ok_or("three capital letters")
        },
        CLUE_IGNORED,
        diagnostics,
    );
    let product = read_value(
        section,
        "edid_product",
        |value| {
            (value.len() == 4 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
                .then(|| value.to_ascii_uppercase())
                .ok_or("four hex digits")
        },
        CLUE_IGNORED,
        diagnostics,
    );
    let serial_number = read_value(
        section,
        "edid_serial_number",
        |value| {
            value
                .parse::<u32>()
                .ok()
                .filter(|number| *number != 0)
                .ok_or("a whole number above zero")
        },
        CLUE_IGNORED,
        diagnostics,
    );
    let position = read_value(
        section,
        "position",
        ScreenPosition::parse,
        CLUE_IGNORED,
        diagnostics,
    );
    let record = ScreenRecord {
        id: id.to_ascii_lowercase(),
        device_path: non_empty_value(section, "device_path"),
        manufacturer: manufacturer.map(|(value, _)| value),
        product: product.map(|(value, _)| value),
        serial_number: serial_number.map(|(value, _)| value),
        serial_text: non_empty_value(section, "edid_serial_text")
            .map(|text| text.trim().to_owned()),
        name: non_empty_value(section, "name"),
        position: position.map(|(value, _)| value),
    };
    if record.device_path.is_none() && record.product.is_none() {
        sink.problem(section, StartProblem::MissingKey { key: "device_path" });
        return None;
    }
    Some(record)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::diagnostic::Diagnostic;
    use crate::config::settings::SettingsStore;

    fn screens(text: &str) -> (Vec<crate::config::screens::ScreenRecord>, usize) {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let store =
            SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        (store.screens().to_vec(), diagnostics.len())
    }

    #[test]
    fn a_screen_record_reads_its_clues_and_reports_a_bad_one() {
        let (read, reports) = screens(
            "[screen.3FA2]\ndevice_path = \\\\?\\DISPLAY#DELA0B4#5&2b&0&UID4352#{e6f07b5f}\n\
             edid_manufacturer = DEL\nedid_product = a0b4\nedid_serial_number = 7716\n\
             edid_serial_text = 5KC7R83 \nname = DELL U2720Q\nposition = right\n",
        );
        assert_eq!(reports, 0);
        let record = &read[0];
        assert_eq!(record.id, "3fa2");
        assert_eq!(record.product.as_deref(), Some("A0B4"));
        assert_eq!(record.serial_number, Some(7716));
        assert_eq!(record.serial_text.as_deref(), Some("5KC7R83"));
        assert_eq!(record.position, Some(crate::config::ScreenPosition::Right));
        let (zero, reports) = screens("[screen.a]\nedid_product = A0B4\nedid_serial_number = 0\n");
        assert_eq!(
            (zero[0].serial_number, reports),
            (None, 1),
            "zero is no serial"
        );
        let (bad, reports) = screens("[screen.a]\nedid_product = A0B4\nedid_manufacturer = Del\n");
        assert_eq!((bad[0].manufacturer.clone(), reports), (None, 1));
    }

    #[test]
    fn a_record_with_neither_a_device_path_nor_a_product_is_not_used() {
        let (read, reports) = screens("[screen.a]\nedid_manufacturer = DEL\nname = Mine\n");
        assert!(read.is_empty());
        assert_eq!(reports, 1);
    }
}
