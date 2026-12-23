//! A bar's modules zone by zone, in the order it draws them: what a named
//! profile shows, each module in its home zone in table order, or what a
//! custom bar's lists say, in the order written. A module listed twice is
//! used at its first place in reading order (start, center, end). The arrays
//! are fixed, so a resolved bar stays a plain copyable value.

// -- Crate Imports --
use super::bar_modules::{BarModule, BarModules, BarZone, BarZones, ZoneEntry};

const MODULE_COUNT: usize = BarModule::ALL.len();

/// One zone's modules in order, each at most once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZoneOrder {
    slots: [Option<BarModule>; MODULE_COUNT],
}

impl ZoneOrder {
    pub fn iter(&self) -> impl Iterator<Item = BarModule> + '_ {
        self.slots.iter().map_while(|slot| *slot)
    }

    pub fn contains(&self, module: BarModule) -> bool {
        self.iter().any(|item| item == module)
    }

    fn push(&mut self, module: BarModule) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(module);
        }
    }

    /// The list a custom bar writes for this zone.
    fn entries(&self) -> Vec<ZoneEntry> {
        self.iter().map(ZoneEntry::Module).collect()
    }
}

/// A bar's three zones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarLineup {
    pub start: ZoneOrder,
    pub center: ZoneOrder,
    pub end: ZoneOrder,
}

impl BarLineup {
    /// `modules`, each in its home zone, in table order.
    pub fn home(modules: BarModules) -> BarLineup {
        let mut lineup = BarLineup::default();
        for module in BarModule::ALL.into_iter().filter(|module| modules.contains(*module)) {
            lineup.zone_mut(module.home()).push(module);
        }
        lineup
    }

    /// What a custom bar's lists show, in the order written; each module at
    /// its first place, and what this build cannot read left out.
    pub fn of_zones(zones: &BarZones) -> BarLineup {
        let mut lineup = BarLineup::default();
        for (zone, entries) in zones.lists() {
            for entry in entries {
                if let ZoneEntry::Module(module) = entry {
                    if !lineup.contains(*module) {
                        lineup.zone_mut(zone).push(*module);
                    }
                }
            }
        }
        lineup
    }

    pub fn zone(&self, zone: BarZone) -> &ZoneOrder {
        match zone {
            BarZone::Start => &self.start,
            BarZone::Center => &self.center,
            BarZone::End => &self.end,
        }
    }

    fn zone_mut(&mut self, zone: BarZone) -> &mut ZoneOrder {
        match zone {
            BarZone::Start => &mut self.start,
            BarZone::Center => &mut self.center,
            BarZone::End => &mut self.end,
        }
    }

    pub fn contains(&self, module: BarModule) -> bool {
        [&self.start, &self.center, &self.end]
            .into_iter()
            .any(|zone| zone.contains(module))
    }

    /// The modules it shows, as a set.
    pub fn modules(&self) -> BarModules {
        BarModule::ALL
            .into_iter()
            .filter(|module| self.contains(*module))
            .fold(BarModules::NONE, BarModules::with)
    }

    /// The lineup with `module` shown: at its place in its home zone when it
    /// is not shown yet.
    pub fn with(self, module: BarModule) -> BarLineup {
        if self.contains(module) {
            return self;
        }
        BarLineup::of_zones(&self.zones().switched(module, true))
    }

    /// Only the modules `keeps` takes, each where it is, in the same order.
    pub fn only(&self, keeps: impl Fn(BarModule) -> bool) -> BarLineup {
        let kept = |zone: &ZoneOrder| {
            let mut order = ZoneOrder::default();
            zone.iter().filter(|module| keeps(*module)).for_each(|module| order.push(module));
            order
        };
        BarLineup { start: kept(&self.start), center: kept(&self.center), end: kept(&self.end) }
    }

    /// The lists a custom bar writes to show this lineup.
    pub fn zones(&self) -> BarZones {
        BarZones {
            start: self.start.entries(),
            center: self.center.entries(),
            end: self.end.entries(),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::BarLineup;
    use crate::config::screens::bar_modules::{BarModule, BarModules, BarZones, parse_zone, zone_text};

    fn lists(start: &str, center: &str, end: &str) -> BarZones {
        BarZones {
            start: parse_zone(start),
            center: parse_zone(center),
            end: parse_zone(end),
        }
    }

    #[test]
    fn a_custom_bar_keeps_its_order_and_a_module_listed_twice_takes_its_first_place() {
        let lineup = BarLineup::of_zones(&lists(
            "clock, start_button, zz_unread",
            "media, start_button",
            "date, telemetry, clock",
        ));
        let order = |zone: &super::ZoneOrder| zone.iter().map(BarModule::token).collect::<Vec<_>>();
        assert_eq!(order(&lineup.start), ["clock", "start_button"]);
        assert_eq!(order(&lineup.center), ["media"]);
        assert_eq!(order(&lineup.end), ["date", "telemetry"]);
        assert!(!lineup.contains(BarModule::Hives));
        assert_eq!(zone_text(&lineup.zones().end), "date, telemetry");
    }

    #[test]
    fn a_named_profile_puts_each_module_home_in_table_order() {
        let lineup = BarLineup::home(BarModules::of(&BarModule::ALL));
        assert_eq!(
            zone_text(&lineup.zones().start),
            "start_button, hives, windows"
        );
        assert_eq!(zone_text(&lineup.zones().center), "media");
        assert_eq!(
            zone_text(&lineup.zones().end),
            "telemetry, tray, quick_settings, clock, date, history, bell"
        );
        assert_eq!(lineup.modules(), BarModules::of(&BarModule::ALL));
        assert_eq!(BarLineup::of_zones(&lineup.zones()), lineup);
    }

    #[test]
    fn showing_a_module_adds_it_home_and_leaves_a_shown_one_where_it_is() {
        let lineup = BarLineup::of_zones(&lists("windows", "", "clock, telemetry"));
        let with_start = lineup.with(BarModule::StartButton);
        assert_eq!(zone_text(&with_start.zones().start), "start_button, windows");
        assert_eq!(zone_text(&with_start.zones().end), "clock, telemetry");
        assert_eq!(lineup.with(BarModule::Clock), lineup);
    }
}
