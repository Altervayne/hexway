//! A setup in one file, to carry to another PC: the parts a person chose,
//! each record and key as written, pictures inline as base64, screens as
//! position-only stubs. Which record or key belongs to which part follows
//! the record registry's classes and the settings key table, never a list
//! of its own. Export writes nothing but its own file; import reads a
//! bundle into one step of fresh records, never trusting what it brings.

// Submodules.
mod base64;
pub(in crate::config) use base64::decode_base64;
#[cfg(test)]
pub(in crate::config) use base64::encode_base64;
#[cfg(test)]
mod bundle_calendar_tests;
#[cfg(test)]
mod bundle_cells_tests;
#[cfg(test)]
mod bundle_dock_tests;
#[cfg(test)]
mod bundle_export_tests;
#[cfg(test)]
mod bundle_garbage_tests;
#[cfg(test)]
mod bundle_glass_tests;
#[cfg(test)]
mod bundle_hostile_tests;
#[cfg(test)]
mod bundle_labels_tests;
#[cfg(test)]
mod bundle_mode_tests;
#[cfg(test)]
mod bundle_older_name_tests;
#[cfg(test)]
mod bundle_panels_tests;
#[cfg(test)]
mod bundle_ring_tests;
#[cfg(test)]
mod bundle_runs_tests;
#[cfg(test)]
mod bundle_side_tests;
#[cfg(test)]
mod bundle_terminal_tests;
#[cfg(test)]
mod bundle_limit_tests;
#[cfg(test)]
mod bundle_tests;
#[cfg(test)]
mod bundle_tray_tests;
mod export;
mod held;
mod import;
mod import_chords;
mod import_layout;
mod import_panels;
mod import_pictures;
mod import_look;
mod import_records;
mod import_ring;
mod import_routines;
mod import_settings;
mod import_side;
mod import_tiles;
mod import_tray;
mod paths;
mod ring_opens;
mod save;

// -- Crate Imports --
use super::look::SettingKey;
use super::records::{RecordClass, record_class_of};
use super::settings::SettingsStore;

pub use export::{ExportPlan, Personal, export_bundle, image_record};
pub use import::{ImportContext, ImportMode, ImportPlan, ImportRefusal, ImportRun, LeftOut, import_bundle};
pub use import_chords::{ChordHolder, HeldChord};
pub use ring_opens::RingOpens;
pub use save::{BundleSaveFailed, save_bundle};

/// The bundle schema this build writes and reads.
pub const BUNDLE_SCHEMA: &str = "1";
/// The most a bundle may hold, read or written, and one picture in it. The
/// record limits below keep a file of that size quick to plan.
pub const BUNDLE_CAP: usize = 16 * 1024 * 1024;
pub const PICTURE_CAP: usize = 5 * 1024 * 1024;

/// The most records of each class one bundle may hold, and of any class in
/// all: a file past one is refused whole, saying which, before anything is
/// planned.
pub const RECORD_LIMITS: [(&str, usize); 14] = [
    ("page", 100),
    ("folder", 500),
    ("tile", 2000),
    ("command", 1000),
    ("routine", 500),
    ("routine_step", 5000),
    ("pin", 200),
    ("image", 200),
    ("tray_icon", 256),
    ("label", 500),
    ("container", 100),
    ("tab", 500),
    ("ring_item", 100),
    ("ring_inner", 500),
];
pub const SECTION_LIMIT: usize = 10_000;

/// A part of a setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundlePart {
    Look,
    Bar,
    Start,
    Commands,
    Keyboard,
    Hives,
    Screens,
}

impl BundlePart {
    pub const ALL: [BundlePart; 7] = [
        BundlePart::Look,
        BundlePart::Bar,
        BundlePart::Start,
        BundlePart::Commands,
        BundlePart::Keyboard,
        BundlePart::Hives,
        BundlePart::Screens,
    ];

    /// The parts a bundle carries unless asked otherwise: hives and screens
    /// point at this PC's windows and screens, so they stay.
    pub const DEFAULT: [BundlePart; 5] = [
        BundlePart::Look,
        BundlePart::Bar,
        BundlePart::Start,
        BundlePart::Commands,
        BundlePart::Keyboard,
    ];

    /// The part as the bundle names it.
    pub fn token(self) -> &'static str {
        match self {
            BundlePart::Look => "look",
            BundlePart::Bar => "bar",
            BundlePart::Start => "start",
            BundlePart::Commands => "commands",
            BundlePart::Keyboard => "keyboard",
            BundlePart::Hives => "hives",
            BundlePart::Screens => "screens",
        }
    }

    fn parse(token: &str) -> Option<BundlePart> {
        BundlePart::ALL
            .into_iter()
            .find(|part| part.token().eq_ignore_ascii_case(token.trim()))
    }
}

/// Whether the record written as `section` came from an imported setup.
pub fn came_from_import(store: &SettingsStore, section: &str) -> bool {
    let (key, marker) = import_records::ORIGIN;
    store
        .record_keys(&|name| name.eq_ignore_ascii_case(section))
        .iter()
        .flat_map(|(_, keys)| keys)
        .any(|(held, value)| held == key && value.trim().eq_ignore_ascii_case(marker))
}

/// The part a record belongs to, by its class.
fn record_part(name: &str) -> Option<BundlePart> {
    Some(match record_class_of(name)? {
        RecordClass::Page
        | RecordClass::Folder
        | RecordClass::Tile
        | RecordClass::Label
        | RecordClass::Container
        | RecordClass::Tab
        | RecordClass::HiddenApp => BundlePart::Start,
        RecordClass::Command
        | RecordClass::Routine
        | RecordClass::RoutineStep
        | RecordClass::RingItem
        | RecordClass::RingInner => BundlePart::Commands,
        RecordClass::Pin | RecordClass::TrayIcon => BundlePart::Bar,
        RecordClass::Screen | RecordClass::Bar => BundlePart::Screens,
        RecordClass::Hive | RecordClass::HiveMember | RecordClass::HiveArrangement => {
            BundlePart::Hives
        }
        RecordClass::Preset | RecordClass::AppIcon => BundlePart::Look,
    })
}

/// The keys that stay on this PC: no part carries them, so an export leaves
/// them out and an import never sets or removes them. The language is the
/// person's own; calendar paths name files on this PC, and an import that
/// replaced its part's keys would erase the person's list whenever the
/// exporting PC had none. The account's name and picture can identify the
/// person as surely as their real name, and an import that lacked them would
/// put the real name back on screen; its layout and notch size follow them,
/// as part of how they are shown. The side button is this PC's mouse.
pub(in crate::config) const STAYS_LOCAL: [SettingKey; 14] = [
    SettingKey::Language,
    SettingKey::CalendarFile(0),
    SettingKey::CalendarFile(1),
    SettingKey::CalendarFile(2),
    SettingKey::CalendarFile(3),
    SettingKey::AccountAlias,
    SettingKey::AccountPicture,
    SettingKey::AccountPictureFocus,
    SettingKey::AccountPictureZoom,
    SettingKey::AccountLayout,
    SettingKey::AccountNotchSize,
    SettingKey::RingSideButton,
    SettingKey::RingMouseClick,
    SettingKey::LookForUpdates,
];

/// The part a settings key belongs to, by its section and name.
fn key_part(key: SettingKey) -> Option<BundlePart> {
    if STAYS_LOCAL.contains(&key) {
        return None;
    }
    Some(match (key.section(), key.name()) {
        ("window_list" | "clock" | "monitoring" | "calendar" | "quick_settings" | "media" | "personality", _) => {
            BundlePart::Bar
        }
        ("start" | "quiet" | "tray" | "history" | "quick_ring", "hotkey") | ("hives", "put_back_hotkey") | ("dock", "step_hotkey") => {
            BundlePart::Keyboard
        }
        ("look" | "colors" | "dock" | "quick_ring", _) => BundlePart::Look,
        ("keys", _) => BundlePart::Keyboard,
        ("quiet", _) => BundlePart::Bar,
        ("start", "hotkey_screen") | ("screens", _) => BundlePart::Screens,
        ("start", _) => BundlePart::Start,
        ("hives", _) => BundlePart::Hives,
        _ => return None,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{STAYS_LOCAL, key_part};
    use crate::config::look::SettingKey;

    #[test]
    fn every_key_travels_in_a_part_or_stays_on_this_pc() {
        for key in SettingKey::ALL {
            assert!(
                key_part(key).is_some() != STAYS_LOCAL.contains(&key),
                "{key:?} has no part and is not listed as staying local"
            );
        }
    }
}
