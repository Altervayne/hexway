//! The `settings.ini` section classifier. The file holds four singletons,
//! matched ignoring ASCII case, and Start's records; any other name is unknown
//! and stays in the file untouched. Device names are never headers here, so there is no monitor
//! shape to match.

// -- Crate Imports --
use crate::config::look::{SECTION_COLORS, SECTION_LOOK, SECTION_START};
use crate::config::start::is_start_record_name;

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
    /// A Start record: a page, folder, tile, command, routine, step or hidden
    /// app, read by the Start reader.
    StartRecord,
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
    } else if is_start_record_name(name) {
        SettingsSection::StartRecord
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
            ("monitoring", SettingsSection::Unknown),
            ("launcher.Files", SettingsSection::Unknown),
            ("Start", SettingsSection::Start),
            ("tile.7f3a0b19", SettingsSection::StartRecord),
            ("routine_step.a.b", SettingsSection::StartRecord),
            ("\\\\.\\DISPLAY1", SettingsSection::Unknown),
            ("bar.main", SettingsSection::Unknown),
            ("look\u{E9}", SettingsSection::Unknown),
        ];
        for (name, expected) in cases {
            assert_eq!(classify_settings_section(name), expected, "{name:?}");
        }
    }
}
