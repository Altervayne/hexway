//! The `settings.ini` section classifier. The file holds its singletons,
//! matched ignoring ASCII case, and the records of every registered class; any
//! other name is unknown and stays in the file untouched. Device names are never
//! headers here, so there is no monitor shape to match.

// -- Crate Imports --
use crate::config::hives::SECTION_HIVES;
use crate::config::status::{
    SECTION_CALENDAR, SECTION_MEDIA, SECTION_PERSONALITY, SECTION_QUICK_SETTINGS, SECTION_QUIET,
};
use crate::config::look::{
    SECTION_CLOCK, SECTION_COLORS, SECTION_DOCK, SECTION_LOOK, SECTION_MONITORING, SECTION_REGION, SECTION_START,
};
use crate::config::records::is_record_name;
use crate::config::screens::SECTION_SCREENS;
use crate::config::windows::SECTION_WINDOW_LIST;

// ######################
// # Section classifier #
// ######################

pub(super) const SECTION_HEXWAY: &str = "hexway";

/// What a `settings.ini` section is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SettingsSection {
    Hexway,
    Look,
    Colors,
    Start,
    WindowList,
    Hives,
    Dock,
    QuickRing,
    Calendar,
    QuickSettings,
    Media,
    Personality,
    Quiet,
    Tray,
    History,
    Updates,
    Keys,
    Account,
    Clock,
    Region,
    Screens,
    Monitoring,
    /// A record of any class in the record registry, read by its class's
    /// reader.
    Record,
    Unknown,
}

/// Classify a `settings.ini` section name.
pub(super) fn classify_settings_section(name: &str) -> SettingsSection {
    if name.eq_ignore_ascii_case(SECTION_HEXWAY) {
        SettingsSection::Hexway
    } else if name.eq_ignore_ascii_case(SECTION_LOOK) {
        SettingsSection::Look
    } else if name.eq_ignore_ascii_case(SECTION_COLORS) {
        SettingsSection::Colors
    } else if name.eq_ignore_ascii_case(SECTION_START) {
        SettingsSection::Start
    } else if name.eq_ignore_ascii_case(SECTION_WINDOW_LIST) {
        SettingsSection::WindowList
    } else if name.eq_ignore_ascii_case(SECTION_HIVES) {
        SettingsSection::Hives
    } else if name.eq_ignore_ascii_case(SECTION_DOCK) {
        SettingsSection::Dock
    } else if name.eq_ignore_ascii_case(crate::config::ring::SECTION_QUICK_RING) {
        SettingsSection::QuickRing
    } else if name.eq_ignore_ascii_case(SECTION_CALENDAR) {
        SettingsSection::Calendar
    } else if name.eq_ignore_ascii_case(SECTION_QUICK_SETTINGS) {
        SettingsSection::QuickSettings
    } else if name.eq_ignore_ascii_case(SECTION_MEDIA) {
        SettingsSection::Media
    } else if name.eq_ignore_ascii_case(SECTION_PERSONALITY) {
        SettingsSection::Personality
    } else if name.eq_ignore_ascii_case(SECTION_QUIET) {
        SettingsSection::Quiet
    } else if name.eq_ignore_ascii_case(crate::config::tray::SECTION_TRAY) {
        SettingsSection::Tray
    } else if name.eq_ignore_ascii_case(crate::config::history_hotkey::SECTION_HISTORY_HOTKEY) {
        SettingsSection::History
    } else if name.eq_ignore_ascii_case(crate::config::update::SECTION_UPDATES) {
        SettingsSection::Updates
    } else if name.eq_ignore_ascii_case(crate::config::keys::SECTION_KEYS) {
        SettingsSection::Keys
    } else if name.eq_ignore_ascii_case(crate::config::account::SECTION_ACCOUNT) {
        SettingsSection::Account
    } else if name.eq_ignore_ascii_case(SECTION_CLOCK) {
        SettingsSection::Clock
    } else if name.eq_ignore_ascii_case(SECTION_REGION) {
        SettingsSection::Region
    } else if name.eq_ignore_ascii_case(SECTION_SCREENS) {
        SettingsSection::Screens
    } else if name.eq_ignore_ascii_case(SECTION_MONITORING) {
        SettingsSection::Monitoring
    } else if is_record_name(name) {
        SettingsSection::Record
    } else {
        SettingsSection::Unknown
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SettingsSection, classify_settings_section};

    #[test]
    fn the_singletons_and_start_records_classify_ignoring_case_and_the_rest_are_unknown() {
        let cases = [
            ("hexway", SettingsSection::Hexway),
            ("HEXWAY", SettingsSection::Hexway),
            ("Look", SettingsSection::Look),
            ("colors", SettingsSection::Colors),
            ("monitoring", SettingsSection::Monitoring),
            ("Clock", SettingsSection::Clock),
            ("screens.a", SettingsSection::Unknown),
            ("launcher.Files", SettingsSection::Unknown),
            ("Start", SettingsSection::Start),
            ("DOCK", SettingsSection::Dock),
            ("Quick_Ring", SettingsSection::QuickRing),
            ("quick_ring.x", SettingsSection::Unknown),
            ("window_list", SettingsSection::WindowList),
            ("HIVES", SettingsSection::Hives),
            ("hive", SettingsSection::Unknown),
            ("tile.7f3a0b19", SettingsSection::Record),
            ("routine_step.a.b", SettingsSection::Record),
            ("pin.66aa77bb", SettingsSection::Record),
            ("hive_member.writing.notes", SettingsSection::Record),
            ("\\\\.\\DISPLAY1", SettingsSection::Unknown),
            ("bar.main", SettingsSection::Record),
            ("Screens", SettingsSection::Screens),
            ("PERSONALITY", SettingsSection::Personality),
            ("personality.mark", SettingsSection::Unknown),
            ("Quiet", SettingsSection::Quiet),
            ("quiet.x", SettingsSection::Unknown),
            ("tray", SettingsSection::Tray),
            ("tray.x", SettingsSection::Unknown),
            ("History", SettingsSection::History),
            ("history.x", SettingsSection::Unknown),
            ("look\u{E9}", SettingsSection::Unknown),
        ];
        for (name, expected) in cases {
            assert_eq!(classify_settings_section(name), expected, "{name:?}");
        }
    }
}
