//! The modules a bar shows and the zone lists a custom bar keeps them in: a
//! comma list per zone, `none` for empty, written in the order kept. A module
//! token this build cannot read is kept where a list edit leaves it, so a
//! newer build's module survives an edit made here; the names of modules to
//! come are reserved, so nothing spends them on something else.

// -- Crate Imports --
use crate::config::look::{parse_token, token_of};

// ###########
// # Modules #
// ###########

/// A module a bar can show, in table order: the order a switched-on module
/// takes in its home zone, and the order the built-in profiles list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarModule {
    StartButton,
    Hives,
    Windows,
    Media,
    Telemetry,
    QuickSettings,
    Clock,
    Date,
}

/// Where along a bar a module sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarZone {
    Start,
    Center,
    End,
}

/// Tokens no module of this build reads, reserved for modules to come: the
/// tray, the notification bell, the keyboard layout chip, world clocks and
/// the agenda line. A list holding one keeps it in place, as any token it
/// cannot read.
pub const RESERVED_TOKENS: [&str; 5] = ["tray", "bell", "keyboard", "world_clock", "agenda"];

impl BarModule {
    pub const ALL: [BarModule; 8] = [
        BarModule::StartButton,
        BarModule::Hives,
        BarModule::Windows,
        BarModule::Media,
        BarModule::Telemetry,
        BarModule::QuickSettings,
        BarModule::Clock,
        BarModule::Date,
    ];

    const TOKENS: [(BarModule, &'static str); 8] = [
        (BarModule::StartButton, "start_button"),
        (BarModule::Hives, "hives"),
        (BarModule::Windows, "windows"),
        (BarModule::Media, "media"),
        (BarModule::Telemetry, "telemetry"),
        (BarModule::QuickSettings, "quick_settings"),
        (BarModule::Clock, "clock"),
        (BarModule::Date, "date"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    /// The zone a switched-on module joins: Start, hives and windows the
    /// start, media the center, the rest the end.
    pub fn home(self) -> BarZone {
        match self {
            BarModule::StartButton | BarModule::Hives | BarModule::Windows => BarZone::Start,
            BarModule::Media => BarZone::Center,
            BarModule::Telemetry | BarModule::QuickSettings | BarModule::Clock | BarModule::Date => {
                BarZone::End
            }
        }
    }

    /// Its place in the table.
    pub fn table_index(self) -> usize {
        self as usize
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// A set of modules: what one bar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarModules {
    bits: u32,
}

impl BarModules {
    pub const NONE: BarModules = BarModules { bits: 0 };

    pub const fn with(self, module: BarModule) -> BarModules {
        BarModules {
            bits: self.bits | module.bit(),
        }
    }

    pub fn contains(self, module: BarModule) -> bool {
        self.bits & module.bit() != 0
    }

    /// The set a list of modules makes.
    pub fn of(modules: &[BarModule]) -> BarModules {
        modules
            .iter()
            .fold(BarModules::NONE, |set, module| set.with(*module))
    }
}

// #########
// # Zones #
// #########

/// One item of a zone list: a module, or a token this build cannot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneEntry {
    Module(BarModule),
    Unreadable(String),
}

/// A zone's list as written: comma separated, `none` for empty.
pub(in crate::config) fn parse_zone(raw_value: &str) -> Vec<ZoneEntry> {
    raw_value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty() && !item.eq_ignore_ascii_case("none"))
        .map(|item| match parse_token(item, &BarModule::TOKENS, "") {
            Ok(module) => ZoneEntry::Module(module),
            Err(_) => ZoneEntry::Unreadable(item.to_owned()),
        })
        .collect()
}

/// A zone's list as Hexway writes it.
pub fn zone_text(entries: &[ZoneEntry]) -> String {
    if entries.is_empty() {
        return "none".to_owned();
    }
    entries
        .iter()
        .map(|entry| match entry {
            ZoneEntry::Module(module) => module.token(),
            ZoneEntry::Unreadable(text) => text.as_str(),
        })
        .collect::<Vec<&str>>()
        .join(", ")
}

/// The three zone lists of a custom bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarZones {
    pub start: Vec<ZoneEntry>,
    pub center: Vec<ZoneEntry>,
    pub end: Vec<ZoneEntry>,
}

impl BarZones {
    /// Each list with its zone, start to end.
    pub fn lists(&self) -> [(BarZone, &Vec<ZoneEntry>); 3] {
        [
            (BarZone::Start, &self.start),
            (BarZone::Center, &self.center),
            (BarZone::End, &self.end),
        ]
    }

    /// The lists with `module` switched on, at its place in its home zone, or
    /// off, taken from every zone. Unreadable tokens stay where they are.
    pub fn switched(&self, module: BarModule, on: bool) -> BarZones {
        let mut zones = self.clone();
        for zone in [&mut zones.start, &mut zones.center, &mut zones.end] {
            zone.retain(|entry| *entry != ZoneEntry::Module(module));
        }
        if on {
            let zone = zones.list_mut(module.home());
            let at = zone
                .iter()
                .position(|entry| {
                    matches!(entry, ZoneEntry::Module(other) if other.table_index() > module.table_index())
                })
                .unwrap_or(zone.len());
            zone.insert(at, ZoneEntry::Module(module));
        }
        zones
    }

    pub(in crate::config) fn list_mut(&mut self, zone: BarZone) -> &mut Vec<ZoneEntry> {
        match zone {
            BarZone::Start => &mut self.start,
            BarZone::Center => &mut self.center,
            BarZone::End => &mut self.end,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarModule, BarZone, BarZones, RESERVED_TOKENS, ZoneEntry, parse_zone, zone_text};

    #[test]
    fn a_zone_list_keeps_what_it_cannot_read_in_place() {
        let zone = parse_zone("start_button, Tray , windows,,none");
        assert_eq!(
            zone,
            [
                ZoneEntry::Module(BarModule::StartButton),
                ZoneEntry::Unreadable("Tray".to_owned()),
                ZoneEntry::Module(BarModule::Windows),
            ]
        );
        assert_eq!(zone_text(&zone), "start_button, Tray, windows");
        assert_eq!(zone_text(&[]), "none");
        assert!(parse_zone("none").is_empty());
    }

    #[test]
    fn the_new_modules_read_and_the_reserved_names_stay_unread() {
        assert_eq!(
            parse_zone("media, Quick_Settings"),
            [
                ZoneEntry::Module(BarModule::Media),
                ZoneEntry::Module(BarModule::QuickSettings)
            ]
        );
        for reserved in RESERVED_TOKENS {
            assert_eq!(parse_zone(reserved), [ZoneEntry::Unreadable(reserved.to_owned())]);
            assert!(BarModule::ALL.iter().all(|module| module.token() != reserved));
        }
        assert_eq!(BarModule::Media.home(), BarZone::Center);
        assert_eq!(BarModule::QuickSettings.home(), BarZone::End);
    }

    #[test]
    fn a_switch_adds_a_module_at_its_place_and_removes_it_from_every_zone() {
        let zones = BarZones {
            start: parse_zone("start_button, tray, windows"),
            center: Vec::new(),
            end: parse_zone("clock"),
        };
        let with_hives = zones.switched(BarModule::Hives, true);
        assert_eq!(
            zone_text(&with_hives.start),
            "start_button, tray, hives, windows"
        );
        let with_date = zones.switched(BarModule::Date, true);
        assert_eq!(zone_text(&with_date.end), "clock, date");
        let with_settings = zones.switched(BarModule::QuickSettings, true);
        assert_eq!(zone_text(&with_settings.end), "quick_settings, clock");
        let with_media = zones.switched(BarModule::Media, true);
        assert_eq!(zone_text(&with_media.center), "media");
        let without_clock = zones.switched(BarModule::Clock, false);
        assert_eq!(zone_text(&without_clock.end), "none");
        assert_eq!(zone_text(&without_clock.start), "start_button, tray, windows");
    }
}
