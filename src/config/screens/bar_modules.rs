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
    /// Other apps' icons, while Hexway holds the tray role.
    Tray,
    QuickSettings,
    Clock,
    Date,
    /// The History element: the latest captures, recordings, picked colours
    /// and measures, with a dot while something new is in.
    History,
    /// The Notifications element: Windows' notification center, Quiet mode
    /// and Focus.
    Bell,
}

/// Where along a bar a module sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarZone {
    Start,
    Center,
    End,
}

/// Tokens no module of this build reads, reserved for modules to come: the
/// keyboard layout chip, world clocks and the agenda line. A list holding one
/// keeps it in place, as any token it cannot read.
pub const RESERVED_TOKENS: [&str; 3] = ["keyboard", "world_clock", "agenda"];

impl BarModule {
    pub const ALL: [BarModule; 11] = [
        BarModule::StartButton,
        BarModule::Hives,
        BarModule::Windows,
        BarModule::Media,
        BarModule::Telemetry,
        BarModule::Tray,
        BarModule::QuickSettings,
        BarModule::Clock,
        BarModule::Date,
        BarModule::History,
        BarModule::Bell,
    ];

    const TOKENS: [(BarModule, &'static str); 11] = [
        (BarModule::StartButton, "start_button"),
        (BarModule::Hives, "hives"),
        (BarModule::Windows, "windows"),
        (BarModule::Media, "media"),
        (BarModule::Telemetry, "telemetry"),
        (BarModule::Tray, "tray"),
        (BarModule::QuickSettings, "quick_settings"),
        (BarModule::Clock, "clock"),
        (BarModule::Date, "date"),
        (BarModule::History, "history"),
        (BarModule::Bell, "bell"),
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
            BarModule::Telemetry
            | BarModule::Tray
            | BarModule::QuickSettings
            | BarModule::Clock
            | BarModule::Date
            | BarModule::History
            | BarModule::Bell => BarZone::End,
        }
    }

    /// The module drawn as one element with it: the clock and the date.
    pub fn drawn_with(self) -> Option<BarModule> {
        match self {
            BarModule::Clock => Some(BarModule::Date),
            BarModule::Date => Some(BarModule::Clock),
            _ => None,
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

    /// The lists with `module` moved past the drawn module beside it in its
    /// zone, toward the zone's end when `later`; every other entry, unreadable
    /// ones included, keeps its order. A module
    /// drawn as one element with another (the clock and the date) moves with
    /// it, from where the pair draws; a move with nothing to pass changes
    /// nothing at all. The media controls draw in the centre wherever they
    /// are written, so they are never passed and never move.
    pub fn moved(&self, module: BarModule, later: bool) -> BarZones {
        if module == BarModule::Media {
            return self.clone();
        }
        let mut zones = self.clone();
        for zone in [&mut zones.start, &mut zones.center, &mut zones.end] {
            let Some(own) = zone.iter().position(|entry| *entry == ZoneEntry::Module(module)) else {
                continue;
            };
            let mate = module
                .drawn_with()
                .and_then(|mate| zone.iter().position(|entry| *entry == ZoneEntry::Module(mate)));
            let mut pair = vec![zone[own].clone()];
            pair.extend(mate.map(|mate| zone[mate].clone()));
            let at = own.min(mate.unwrap_or(own));
            let mut taken = [Some(own), mate];
            taken.sort_unstable_by(|first, second| second.cmp(first));
            for index in taken.into_iter().flatten() {
                zone.remove(index);
            }
            let is_module = |index: &usize| matches!(zone[*index], ZoneEntry::Module(beside) if beside != BarModule::Media);
            let beside = if later {
                (at..zone.len()).find(is_module).map(|beside| beside + 1)
            } else {
                (0..at).rev().find(is_module)
            };
            let Some(to) = beside else {
                return self.clone();
            };
            zone.splice(to..to, pair);
            break;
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
    fn a_move_steps_past_the_module_beside_and_keeps_every_other_entry_in_order() {
        let zones = BarZones {
            start: parse_zone("start_button, windows"),
            center: Vec::new(),
            end: parse_zone("telemetry, zz_unread, clock, date"),
        };
        assert_eq!(zone_text(&zones.moved(BarModule::Telemetry, true).end), "zz_unread, clock, telemetry, date");
        assert_eq!(zone_text(&zones.moved(BarModule::Clock, false).end), "clock, date, telemetry, zz_unread");
        assert_eq!(zone_text(&zones.moved(BarModule::Date, true).end), "telemetry, zz_unread, clock, date");
        assert_eq!(zones.moved(BarModule::Media, true), zones, "a module not listed moves nothing");
        let start = BarZones {
            start: parse_zone("start_button, hives, windows"),
            center: Vec::new(),
            end: parse_zone("telemetry, quick_settings, clock"),
        };
        let written = BarZones {
            start: Vec::new(),
            center: Vec::new(),
            end: parse_zone("telemetry, media, quick_settings"),
        };
        let past = written.moved(BarModule::QuickSettings, false);
        assert_eq!(zone_text(&past.end), "quick_settings, telemetry, media", "media written in End is never passed");
        assert_eq!(written.moved(BarModule::Telemetry, false), written);
        let last = BarZones {
            end: parse_zone("telemetry, media"),
            ..written.clone()
        };
        assert_eq!(last.moved(BarModule::Telemetry, true), last, "only media beside: nothing to pass");
        assert_eq!(written.moved(BarModule::Media, true), written, "media itself never moves");
        let earlier = start.moved(BarModule::Windows, false);
        assert_eq!(zone_text(&earlier.start), "start_button, windows, hives", "past the nearest");
        let past_settings = start.moved(BarModule::Telemetry, true);
        assert_eq!(zone_text(&past_settings.end), "quick_settings, telemetry, clock", "past the next module only");
    }

    #[test]
    fn the_clock_and_the_date_move_as_the_one_element_they_draw_as() {
        let zones = |end: &str| BarZones {
            start: Vec::new(),
            center: Vec::new(),
            end: parse_zone(end),
        };
        let together = zones("clock, date, telemetry");
        assert_eq!(together.moved(BarModule::Date, false), together, "nothing to pass: no change");
        assert_eq!(together.moved(BarModule::Clock, false), together);
        assert_eq!(zone_text(&together.moved(BarModule::Clock, true).end), "telemetry, clock, date");
        assert_eq!(zone_text(&together.moved(BarModule::Date, true).end), "telemetry, date, clock");
        let apart = zones("telemetry, date, zz_unread, clock");
        assert_eq!(zone_text(&apart.moved(BarModule::Clock, false).end), "clock, date, telemetry, zz_unread");
        let alone = zones("date, telemetry");
        assert_eq!(zone_text(&alone.moved(BarModule::Date, true).end), "telemetry, date");
    }

    #[test]
    fn a_zone_list_keeps_what_it_cannot_read_in_place() {
        let zone = parse_zone("start_button, Zz_Unread , windows,,none");
        assert_eq!(
            zone,
            [
                ZoneEntry::Module(BarModule::StartButton),
                ZoneEntry::Unreadable("Zz_Unread".to_owned()),
                ZoneEntry::Module(BarModule::Windows),
            ]
        );
        assert_eq!(zone_text(&zone), "start_button, Zz_Unread, windows");
        assert_eq!(zone_text(&[]), "none");
        assert!(parse_zone("none").is_empty());
    }

    #[test]
    fn the_new_modules_read_and_the_reserved_names_stay_unread() {
        assert_eq!(
            parse_zone("media, Quick_Settings, TRAY"),
            [
                ZoneEntry::Module(BarModule::Media),
                ZoneEntry::Module(BarModule::QuickSettings),
                ZoneEntry::Module(BarModule::Tray),
            ]
        );
        assert_eq!(BarModule::Tray.home(), BarZone::End);
        let zones = BarZones { start: Vec::new(), center: Vec::new(), end: parse_zone("telemetry, quick_settings, clock") };
        assert_eq!(zone_text(&zones.switched(BarModule::Tray, true).end), "telemetry, tray, quick_settings, clock");
        for reserved in RESERVED_TOKENS {
            assert_eq!(parse_zone(reserved), [ZoneEntry::Unreadable(reserved.to_owned())]);
            assert!(BarModule::ALL.iter().all(|module| module.token() != reserved));
        }
        assert_eq!(BarModule::Media.home(), BarZone::Center);
        assert_eq!(BarModule::QuickSettings.home(), BarZone::End);
    }

    #[test]
    fn history_reads_as_a_token_lands_just_before_the_bell_and_moves_both_ways() {
        assert_eq!(parse_zone("History"), [ZoneEntry::Module(BarModule::History)]);
        assert_eq!(BarModule::History.token(), "history");
        assert_eq!(BarModule::History.home(), BarZone::End);
        assert!(!RESERVED_TOKENS.contains(&"history"));
        let tokens: Vec<&str> = BarModule::ALL.iter().map(|module| module.token()).collect();
        assert_eq!(tokens.len(), 11);
        assert_eq!(tokens[tokens.len() - 2..], ["history", "bell"], "table order: just before the bell");
        let zones = BarZones { start: Vec::new(), center: Vec::new(), end: parse_zone("telemetry, clock, date, bell") };
        let switched = zones.switched(BarModule::History, true);
        assert_eq!(zone_text(&switched.end), "telemetry, clock, date, history, bell");
        assert_eq!(zone_text(&switched.switched(BarModule::History, false).end), "telemetry, clock, date, bell");
        let end = BarZones { end: parse_zone("telemetry, history, bell"), ..zones.clone() };
        assert_eq!(zone_text(&end.moved(BarModule::History, true).end), "telemetry, bell, history");
        assert_eq!(zone_text(&end.moved(BarModule::History, false).end), "history, telemetry, bell");
        let after_bell = end.moved(BarModule::History, true);
        assert_eq!(after_bell.moved(BarModule::History, true), after_bell, "nothing past the end to pass");
    }

    #[test]
    fn a_switch_adds_a_module_at_its_place_and_removes_it_from_every_zone() {
        let zones = BarZones {
            start: parse_zone("start_button, zz_unread, windows"),
            center: Vec::new(),
            end: parse_zone("clock"),
        };
        let with_hives = zones.switched(BarModule::Hives, true);
        assert_eq!(
            zone_text(&with_hives.start),
            "start_button, zz_unread, hives, windows"
        );
        let with_date = zones.switched(BarModule::Date, true);
        assert_eq!(zone_text(&with_date.end), "clock, date");
        let with_settings = zones.switched(BarModule::QuickSettings, true);
        assert_eq!(zone_text(&with_settings.end), "quick_settings, clock");
        let with_media = zones.switched(BarModule::Media, true);
        assert_eq!(zone_text(&with_media.center), "media");
        let without_clock = zones.switched(BarModule::Clock, false);
        assert_eq!(zone_text(&without_clock.end), "none");
        assert_eq!(zone_text(&without_clock.start), "start_button, zz_unread, windows");
    }
}
