//! The `config.ini` section classifier. A section's class comes from its name
//! alone, ignoring ASCII case: the scalar `[look]`, `[colors]`, `[monitoring]`,
//! `[clock]`, `[start]`, `[window_list]`, `[hives]`, `[dock]`, `[quick_ring]`, `[calendar]`, `[quick_settings]`, `[media]`
//! `[personality]`, `[quiet]`, `[tray]`, `[history]`, `[updates]`, `[account]` and `[shell]` sections, the bare `[launcher]` and named `[launcher.<name>]`
//! entries, and monitor sections shaped `\\.\DISPLAY<digits>`. Any other name
//! is unknown, never a preference for a monitor that does not exist.

// -- Crate Imports --
use super::hives::SECTION_HIVES;
use super::update::SECTION_UPDATES;
use super::status::{SECTION_CALENDAR, SECTION_MEDIA, SECTION_PERSONALITY, SECTION_QUICK_SETTINGS, SECTION_QUIET};
use super::screens::SECTION_SCREENS;
use super::shell_lock::SECTION_SHELL;
use super::look::{
    SECTION_CLOCK, SECTION_COLORS, SECTION_DOCK, SECTION_LOOK, SECTION_MONITORING, SECTION_REGION, SECTION_START,
};
use super::windows::SECTION_WINDOW_LIST;

// ######################
// # Section classifier #
// ######################

const SECTION_LAUNCHER: &str = "launcher";

// The prefix of a named launcher-entry section (`[launcher.Terminal]`). The text
// after it is the entry's default label.
pub(super) const LAUNCHER_SECTION_PREFIX: &str = "launcher.";

// A monitor section is this prefix followed by one or more ASCII digits: the GDI
// display device names the platform reports (`\\.\DISPLAY1`).
const MONITOR_DEVICE_NAME_PREFIX: &str = "\\\\.\\DISPLAY";

/// What a section is, decided by its name alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SectionClass {
    Look,
    Colors,
    Monitoring,
    Clock,
    Region,
    Screens,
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
    Shell,
    BareLauncher,
    NamedLauncher,
    Monitor,
    Unknown,
}

/// Classify a section name. The scalar sections come first, then launchers,
/// then the monitor shape. Launchers are tested before monitors so a
/// `[launcher.<name>]` header can never be read as a device name; the monitor
/// shape cannot match one anyway, and the order keeps that explicit.
pub(super) fn classify_section(name: &str) -> SectionClass {
    if name.eq_ignore_ascii_case(SECTION_LOOK) {
        SectionClass::Look
    } else if name.eq_ignore_ascii_case(SECTION_COLORS) {
        SectionClass::Colors
    } else if name.eq_ignore_ascii_case(SECTION_MONITORING) {
        SectionClass::Monitoring
    } else if name.eq_ignore_ascii_case(SECTION_CLOCK) {
        SectionClass::Clock
    } else if name.eq_ignore_ascii_case(SECTION_REGION) {
        SectionClass::Region
    } else if name.eq_ignore_ascii_case(SECTION_SCREENS) {
        SectionClass::Screens
    } else if name.eq_ignore_ascii_case(SECTION_START) {
        SectionClass::Start
    } else if name.eq_ignore_ascii_case(SECTION_WINDOW_LIST) {
        SectionClass::WindowList
    } else if name.eq_ignore_ascii_case(SECTION_HIVES) {
        SectionClass::Hives
    } else if name.eq_ignore_ascii_case(SECTION_DOCK) {
        SectionClass::Dock
    } else if name.eq_ignore_ascii_case(super::ring::SECTION_QUICK_RING) {
        SectionClass::QuickRing
    } else if name.eq_ignore_ascii_case(SECTION_CALENDAR) {
        SectionClass::Calendar
    } else if name.eq_ignore_ascii_case(SECTION_QUICK_SETTINGS) {
        SectionClass::QuickSettings
    } else if name.eq_ignore_ascii_case(SECTION_MEDIA) {
        SectionClass::Media
    } else if name.eq_ignore_ascii_case(SECTION_PERSONALITY) {
        SectionClass::Personality
    } else if name.eq_ignore_ascii_case(SECTION_QUIET) {
        SectionClass::Quiet
    } else if name.eq_ignore_ascii_case(super::tray::SECTION_TRAY) {
        SectionClass::Tray
    } else if name.eq_ignore_ascii_case(super::history_hotkey::SECTION_HISTORY_HOTKEY) {
        SectionClass::History
    } else if name.eq_ignore_ascii_case(SECTION_UPDATES) {
        SectionClass::Updates
    } else if name.eq_ignore_ascii_case(super::keys::SECTION_KEYS) {
        SectionClass::Keys
    } else if name.eq_ignore_ascii_case(super::account::SECTION_ACCOUNT) {
        SectionClass::Account
    } else if name.eq_ignore_ascii_case(SECTION_SHELL) {
        SectionClass::Shell
    } else if name.eq_ignore_ascii_case(SECTION_LAUNCHER) {
        SectionClass::BareLauncher
    } else if has_prefix_ignoring_ascii_case(name, LAUNCHER_SECTION_PREFIX) {
        SectionClass::NamedLauncher
    } else if is_monitor_device_name(name) {
        SectionClass::Monitor
    } else {
        SectionClass::Unknown
    }
}

/// Whether a name is `\\.\DISPLAY` (any case) followed by digits and nothing
/// else.
fn is_monitor_device_name(name: &str) -> bool {
    has_prefix_ignoring_ascii_case(name, MONITOR_DEVICE_NAME_PREFIX)
        && name
            .get(MONITOR_DEVICE_NAME_PREFIX.len()..)
            .is_some_and(|digits| {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
            })
}

/// Whether text starts with an ASCII prefix, ignoring ASCII case. Slices with
/// `get`, never by index: a non-ASCII name would panic on a byte index, and a
/// `Some` slice of an ASCII prefix's length is on a char boundary.
fn has_prefix_ignoring_ascii_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SectionClass, classify_section};

    #[test]
    fn section_names_classify_ignoring_ascii_case() {
        let cases = [
            ("look", SectionClass::Look),
            ("LOOK", SectionClass::Look),
            ("Colors", SectionClass::Colors),
            ("Monitoring", SectionClass::Monitoring),
            ("START", SectionClass::Start),
            ("Dock", SectionClass::Dock),
            ("dock.x", SectionClass::Unknown),
            ("Quick_Ring", SectionClass::QuickRing),
            ("quick_ring.x", SectionClass::Unknown),
            ("Personality", SectionClass::Personality),
            ("QUIET", SectionClass::Quiet),
            ("quiet.x", SectionClass::Unknown),
            ("Tray", SectionClass::Tray),
            ("tray.x", SectionClass::Unknown),
            ("Keys", SectionClass::Keys),
            ("keys.x", SectionClass::Unknown),
            ("tray_icon.x", SectionClass::Unknown),
            ("Shell", SectionClass::Shell),
            ("shell.x", SectionClass::Unknown),
            ("quick_settings", SectionClass::QuickSettings),
            ("LAUNCHER", SectionClass::BareLauncher),
            ("launcher.", SectionClass::NamedLauncher),
            ("Launcher.Terminal", SectionClass::NamedLauncher),
            ("launcher.\u{E9}", SectionClass::NamedLauncher),
            ("\\\\.\\DISPLAY1", SectionClass::Monitor),
            ("\\\\.\\display12", SectionClass::Monitor),
        ];
        for (name, expected) in cases {
            assert_eq!(classify_section(name), expected, "{name:?}");
        }
    }

    #[test]
    fn near_misses_are_unknown() {
        let names = [
            "",
            "bar",
            "BAR",
            "lookx",
            "color",
            "launcherX",
            "launch",
            "launchers.A",
            "launcher_A",
            // A two-byte character straddles the length of the `launcher.` prefix.
            "launcher\u{E9}",
            "launch\u{E9}r.A",
            "\u{E9}bar",
            "bar\u{E9}",
            "DISPLAY1",
            "\\\\.\\DISPLAY",
            "\\\\.\\DISPLAY1x",
            "\\\\.\\DISPLAY 1",
            "\\\\.\\DISPLAY-1",
            "\\\\\\\\.\\\\DISPLAY1",
            "\\\\.\\DISPLA\u{C9}1",
            // A two-byte character straddles the length of the `\\.\DISPLAY` prefix.
            "\\\\.\\DISPLA\u{C9}",
            // Digits that are not ASCII: Arabic-Indic one, fullwidth one.
            "\\\\.\\DISPLAY\u{661}",
            "\\\\.\\DISPLAY\u{FF11}",
            "\\\\.\\DISPLAY1\u{FF11}",
        ];
        for name in names {
            assert_eq!(classify_section(name), SectionClass::Unknown, "{name:?}");
        }
    }
}
