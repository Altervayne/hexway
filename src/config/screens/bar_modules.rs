//! The modules a bar shows and the zone lists a custom bar keeps them in: a
//! comma list per zone, `none` for empty, written in the order kept. A module
//! token this build cannot read is kept where a list edit leaves it, so a
//! newer build's module survives an edit made here.

// -- Crate Imports --
use crate::config::look::{parse_token, token_of};

// ###########
// # Modules #
// ###########

/// A module a bar can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarModule {
    StartButton,
    Hives,
    Windows,
    Telemetry,
    Clock,
    Date,
}

impl BarModule {
    pub const ALL: [BarModule; 6] = [
        BarModule::StartButton,
        BarModule::Hives,
        BarModule::Windows,
        BarModule::Telemetry,
        BarModule::Clock,
        BarModule::Date,
    ];

    const TOKENS: [(BarModule, &'static str); 6] = [
        (BarModule::StartButton, "start_button"),
        (BarModule::Hives, "hives"),
        (BarModule::Windows, "windows"),
        (BarModule::Telemetry, "telemetry"),
        (BarModule::Clock, "clock"),
        (BarModule::Date, "date"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    /// Whether a switched-on module joins the bar's start zone: Start, hives
    /// and windows do, the rest join its end.
    fn starts_the_bar(self) -> bool {
        matches!(
            self,
            BarModule::StartButton | BarModule::Hives | BarModule::Windows
        )
    }

    const fn bit(self) -> u8 {
        match self {
            BarModule::StartButton => 1 << 0,
            BarModule::Hives => 1 << 1,
            BarModule::Windows => 1 << 2,
            BarModule::Telemetry => 1 << 3,
            BarModule::Clock => 1 << 4,
            BarModule::Date => 1 << 5,
        }
    }
}

/// A set of modules: what one bar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarModules {
    bits: u8,
}

impl BarModules {
    pub const NONE: BarModules = BarModules { bits: 0 };
    pub const ALL: BarModules = BarModules { bits: 0b11_1111 };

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
    /// The modules the lists name, each once.
    pub fn modules(&self) -> BarModules {
        [&self.start, &self.center, &self.end]
            .into_iter()
            .flatten()
            .fold(BarModules::NONE, |set, entry| match entry {
                ZoneEntry::Module(module) => set.with(*module),
                ZoneEntry::Unreadable(_) => set,
            })
    }

    /// The lists `modules` makes, each module in its home zone in table order.
    pub fn of(modules: BarModules) -> BarZones {
        let mut zones = BarZones::default();
        for module in BarModule::ALL {
            if modules.contains(module) {
                zones.home_of(module).push(ZoneEntry::Module(module));
            }
        }
        zones
    }

    /// The lists with `module` switched on, at its place in its home zone, or
    /// off, taken from every zone. Unreadable tokens stay where they are.
    pub fn switched(&self, module: BarModule, on: bool) -> BarZones {
        let mut zones = self.clone();
        for zone in [&mut zones.start, &mut zones.center, &mut zones.end] {
            zone.retain(|entry| *entry != ZoneEntry::Module(module));
        }
        if on {
            let order = |entry: &ZoneEntry| match entry {
                ZoneEntry::Module(other) => BarModule::ALL.iter().position(|item| item == other),
                ZoneEntry::Unreadable(_) => None,
            };
            let place = BarModule::ALL.iter().position(|item| *item == module);
            let zone = zones.home_of(module);
            let at = zone
                .iter()
                .position(|entry| order(entry).is_some_and(|other| Some(other) > place))
                .unwrap_or(zone.len());
            zone.insert(at, ZoneEntry::Module(module));
        }
        zones
    }

    /// The list a switched-on `module` joins.
    fn home_of(&mut self, module: BarModule) -> &mut Vec<ZoneEntry> {
        if module.starts_the_bar() {
            &mut self.start
        } else {
            &mut self.end
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarModule, BarModules, BarZones, ZoneEntry, parse_zone, zone_text};

    #[test]
    fn a_zone_list_keeps_what_it_cannot_read_in_place() {
        let zone = parse_zone("start_button, Media , windows,,none");
        assert_eq!(
            zone,
            [
                ZoneEntry::Module(BarModule::StartButton),
                ZoneEntry::Unreadable("Media".to_owned()),
                ZoneEntry::Module(BarModule::Windows),
            ]
        );
        assert_eq!(zone_text(&zone), "start_button, Media, windows");
        assert_eq!(zone_text(&[]), "none");
        assert!(parse_zone("none").is_empty());
    }

    #[test]
    fn a_switch_adds_a_module_at_its_place_and_removes_it_from_every_zone() {
        let zones = BarZones {
            start: parse_zone("start_button, media, windows"),
            center: Vec::new(),
            end: parse_zone("clock"),
        };
        let with_hives = zones.switched(BarModule::Hives, true);
        assert_eq!(
            zone_text(&with_hives.start),
            "start_button, media, hives, windows"
        );
        let with_date = zones.switched(BarModule::Date, true);
        assert_eq!(zone_text(&with_date.end), "clock, date");
        let without_clock = zones.switched(BarModule::Clock, false);
        assert_eq!(zone_text(&without_clock.end), "none");
        assert_eq!(zone_text(&without_clock.start), "start_button, media, windows");
        let modules = with_date.modules();
        assert!(modules.contains(BarModule::Date) && !modules.contains(BarModule::Hives));
    }

    #[test]
    fn zones_from_a_set_put_each_module_home() {
        let set = BarModules::of(&[BarModule::Clock, BarModule::Windows, BarModule::StartButton]);
        let zones = BarZones::of(set);
        assert_eq!(zone_text(&zones.start), "start_button, windows");
        assert_eq!(zone_text(&zones.end), "clock");
        assert_eq!(zones.modules(), set);
    }
}
