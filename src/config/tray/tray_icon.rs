//! `[tray_icon.<id>]`: where the person placed one tray icon, on the bar or
//! among the hidden icons, and its order there. A record is born only when
//! the person moves an icon; an icon with none takes Windows' own choice,
//! else the hidden icons. An icon is named by its app's GUID, which matches
//! alone, or by its id together with its app (`app:` an AppUserModelID, or
//! `path:` a program). No tooltip, picture or label is ever kept. What a
//! record lacks is reported and the record kept in the file; a second record
//! for one icon is reported and the first in the file used, and past 256 the
//! rest are kept unused.

// -- Crate Imports --
use super::guid_text::parse_guid;
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::{AppIconTarget, StartProblem, StartRecordSink, TileTarget, is_record_id, read_order};
use crate::config::values::{read_value, report_unknown_keys};

/// The most tray icon records used.
pub const MOST_TRAY_RECORDS: usize = 256;
/// The keys a record knows.
pub(in crate::config) const TRAY_ICON_KEYS: [&str; 5] = ["app", "guid", "uid", "place", "order"];

/// Where an icon shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayPlace {
    /// On the bar, beside the chevron.
    Bar,
    /// Behind the chevron, among the hidden icons.
    Hidden,
}

impl TrayPlace {
    /// The place as a record writes it.
    pub fn token(self) -> &'static str {
        match self {
            TrayPlace::Bar => "bar",
            TrayPlace::Hidden => "hidden",
        }
    }

    fn parse(value: &str) -> Result<TrayPlace, &'static str> {
        match value.trim().to_ascii_lowercase().as_str() {
            "bar" => Ok(TrayPlace::Bar),
            "hidden" => Ok(TrayPlace::Hidden),
            _ => Err("bar or hidden"),
        }
    }
}

/// What names an icon within its app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraySlot {
    /// The app's own GUID for the icon.
    Guid(u128),
    /// The app's id for the icon, with its window.
    Uid(u32),
}

/// One usable record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIconRecord {
    /// The id in lower case.
    pub id: String,
    /// The app; required unless the slot is a GUID.
    pub app: Option<AppIconTarget>,
    pub slot: TraySlot,
    /// `None` when the place cannot be read: the icon takes its default place.
    pub place: Option<TrayPlace>,
    pub order: Option<u32>,
}

impl TrayIconRecord {
    /// The record's section name.
    pub fn record_name(&self) -> String {
        format!("tray_icon.{}", self.id)
    }

    /// Whether `other` names the same icon.
    pub fn same_icon(&self, other: &TrayIconRecord) -> bool {
        match (self.slot, other.slot) {
            (TraySlot::Guid(one), TraySlot::Guid(two)) => one == two,
            (TraySlot::Uid(one), TraySlot::Uid(two)) => {
                one == two && matches!((&self.app, &other.app), (Some(mine), Some(theirs)) if mine.same_as(theirs))
            }
            _ => false,
        }
    }
}

/// The usable records, in file order: the first for each icon, the first 256.
pub(in crate::config) fn read_tray_icons(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> Vec<TrayIconRecord> {
    let mut sink = StartRecordSink { diagnostics };
    let mut records: Vec<TrayIconRecord> = Vec::new();
    let mut over = false;
    for section in document.sections() {
        if record_class_of(&section.name) != Some(RecordClass::TrayIcon) {
            continue;
        }
        let Some(record) = read_record(section, &mut sink) else {
            continue;
        };
        if records.iter().any(|kept| kept.same_icon(&record)) {
            sink.problem(section, StartProblem::SecondTrayIcon);
        } else if records.len() >= MOST_TRAY_RECORDS {
            if !std::mem::replace(&mut over, true) {
                sink.problem(section, StartProblem::TrayIconsOverCap);
            }
        } else {
            records.push(record);
        }
    }
    records
}

fn read_record(section: &IniSection, sink: &mut StartRecordSink<'_>) -> Option<TrayIconRecord> {
    report_unknown_keys(section, &TRAY_ICON_KEYS, sink.diagnostics);
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    let app = read_value(
        section,
        "app",
        |value| {
            let target = TileTarget::parse(value).map_err(|_| "an app: or path: target")?;
            AppIconTarget::of_tile(&target).ok_or("an app: or path: target")
        },
        "no app",
        sink.diagnostics,
    )
    .map(|(app, _)| app);
    let guid = read_value(section, "guid", |value| parse_guid(value).ok_or("a GUID"), "no GUID", sink.diagnostics);
    let uid = read_value(
        section,
        "uid",
        |value| value.trim().parse::<u32>().map_err(|_| "a whole number from 0 to 4294967295"),
        "no id",
        sink.diagnostics,
    );
    let slot = match (guid, uid) {
        (Some((guid, _)), uid) => {
            if uid.is_some() {
                sink.problem(section, StartProblem::TrayIdBesideGuid);
            }
            TraySlot::Guid(guid)
        }
        (None, Some((uid, _))) => TraySlot::Uid(uid),
        (None, None) => {
            sink.problem(section, StartProblem::MissingKey { key: "guid or uid" });
            return None;
        }
    };
    if matches!(slot, TraySlot::Uid(_)) && app.is_none() {
        sink.problem(section, StartProblem::MissingKey { key: "app" });
        return None;
    }
    let place = read_value(section, "place", TrayPlace::parse, "its default place", sink.diagnostics).map(|(place, _)| place);
    if section.entry("place").is_none_or(|entry| entry.value.is_empty()) {
        sink.problem(section, StartProblem::NoTrayPlace);
    }
    Some(TrayIconRecord {
        id: id.to_ascii_lowercase(),
        app,
        slot,
        place,
        order: read_order(section, sink),
    })
}
