//! Where each module of a bar's lineup draws. A zone draws its modules in
//! the order its list gives. A module this layout cannot hold where it is
//! written draws in its home zone instead, after that zone's own modules:
//! effective only, the list is never rewritten. The start zone holds the
//! Start button (the window list follows the fixed modules on its own), the
//! center holds media, the end holds telemetry, the status modules, the
//! clock, History and the Notifications element. The clock and the date are one
//! element, placed where the first of them is, and the world clocks stand
//! just before it. Hexway's indicators stand just before the status cluster,
//! where the tray group ends.

// -- Crate Imports --
use super::layout::Zone;
use super::spec::ModuleKind;
use crate::config::{BarLineup, BarModule, BarZone};
use crate::ui::status::IndicatorKind;

/// The written zones, start to end, and the zone each draws as.
const ZONES: [(BarZone, Zone); 3] = [
    (BarZone::Start, Zone::Start),
    (BarZone::Center, Zone::Center),
    (BarZone::End, Zone::End),
];

fn zone_index(zone: BarZone) -> usize {
    ZONES
        .iter()
        .position(|(written, _)| *written == zone)
        .unwrap_or(0)
}

/// The element a module draws as, if it is one element of its own; the
/// window list draws `hives` and `windows` together, apart from these.
fn kind_of(module: BarModule) -> Option<ModuleKind> {
    match module {
        BarModule::StartButton => Some(ModuleKind::StartButton),
        BarModule::Media => Some(ModuleKind::Media),
        BarModule::Telemetry => Some(ModuleKind::Telemetry),
        BarModule::QuickSettings => Some(ModuleKind::QuickSettings),
        BarModule::Clock | BarModule::Date => Some(ModuleKind::Clock),
        BarModule::History => Some(ModuleKind::History),
        BarModule::Bell => Some(ModuleKind::Bell),
        BarModule::Hives | BarModule::Windows | BarModule::Tray => None,
    }
}

/// Each zone's elements, start, center and end, in drawing order; `world`
/// world clocks stand just before the clock, and the `indicators` that show
/// just before the status cluster. With a tray of `tray` icons on the bar
/// (none while the tray shows nothing), the tray draws its chevron and its
/// cells where it is written.
pub(super) fn drawn_kinds(
    lineup: &BarLineup,
    world: u8,
    indicators: &[IndicatorKind],
    tray: Option<usize>,
) -> [(Zone, Vec<ModuleKind>); 3] {
    let mut written: Vec<(BarZone, BarModule)> = Vec::new();
    let mut homed: Vec<BarModule> = Vec::new();
    for (zone, _) in ZONES {
        for module in lineup.zone(zone).iter() {
            if module.home() == zone {
                written.push((zone, module));
            } else {
                homed.push(module);
            }
        }
    }
    let placed = written
        .into_iter()
        .chain(homed.into_iter().map(|module| (module.home(), module)));
    let mut zones = ZONES.map(|(_, zone)| (zone, Vec::new()));
    for (zone, module) in placed {
        let kinds = &mut zones[zone_index(zone)].1;
        if let (BarModule::Tray, Some(cells)) = (module, tray) {
            if !kinds.contains(&ModuleKind::TrayChevron) {
                kinds.push(ModuleKind::TrayChevron);
                kinds.extend((0..cells.min(usize::from(u8::MAX))).map(|slot| ModuleKind::TrayIcon(slot as u8)));
            }
        }
        if let Some(kind) = kind_of(module).filter(|kind| !kinds.contains(kind)) {
            if kind == ModuleKind::Clock && world > 0 {
                kinds.push(ModuleKind::WorldClocks(world));
            }
            if kind == ModuleKind::QuickSettings {
                kinds.extend(indicators.iter().map(|indicator| ModuleKind::Indicator(*indicator)));
            }
            kinds.push(kind);
        }
    }
    zones
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::drawn_kinds;
    use crate::config::{BarLineup, BarModule, BarModules, BarZones};
    use crate::config::{ZoneEntry, zone_text};
    use crate::ui::bar::ModuleKind;

    fn lineup(start: &[crate::config::BarModule], end: &[crate::config::BarModule]) -> BarLineup {
        let entries = |modules: &[crate::config::BarModule]| {
            modules.iter().map(|module| ZoneEntry::Module(*module)).collect()
        };
        BarLineup::of_zones(&BarZones {
            start: entries(start),
            center: Vec::new(),
            end: entries(end),
        })
    }

    #[test]
    fn the_end_zone_draws_in_the_order_its_list_gives() {
        use crate::config::BarModule::{Clock, Date, StartButton, Telemetry, Windows};
        let zones = drawn_kinds(&lineup(&[StartButton, Windows], &[Date, Telemetry, Clock]), 0, &[], None);
        assert_eq!(zones[0].1, [ModuleKind::StartButton]);
        assert_eq!(zones[2].1, [ModuleKind::Clock, ModuleKind::Telemetry]);
        let usual = drawn_kinds(&BarLineup::home(BarModules::of(&BarModule::ALL)), 0, &[], None);
        assert_eq!(usual[0].1, [ModuleKind::StartButton]);
        assert_eq!(usual[1].1, [ModuleKind::Media]);
        assert_eq!(
            usual[2].1,
            [
                ModuleKind::Telemetry,
                ModuleKind::QuickSettings,
                ModuleKind::Clock,
                ModuleKind::History,
                ModuleKind::Bell,
            ],
            "History lands just before the bell"
        );
        assert_eq!(zone_text(&BarLineup::home(BarModules::of(&BarModule::ALL)).zones().center), "media");
    }

    #[test]
    fn a_bar_lays_its_end_out_in_the_written_order() {
        use crate::config::BarModule::{Clock, StartButton, Telemetry};
        use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
        use crate::render::LogicalSize;
        use crate::ui::bar::layout::{Zone, lay_out};
        use crate::ui::bar::layout_tests::spec;
        use crate::ui::bar::window_list::WindowListInput;
        let mut look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        look.lineup = lineup(&[StartButton], &[Clock, Telemetry]);
        let bar = crate::ui::bar::Bar::new(look, crate::locale::Catalog::english());
        let end = bar.modules_for(Zone::End);
        let size = LogicalSize {
            width: 1920.0,
            height: 48.0,
        };
        let layout = lay_out(&look, size, &bar.modules_for(Zone::Start), &end, &WindowListInput::default());
        let left_of = |kind: ModuleKind| {
            layout
                .elements
                .iter()
                .find(|element| element.kind == kind)
                .map(|element| element.visual.left)
        };
        assert!(left_of(ModuleKind::Clock) < left_of(ModuleKind::Telemetry));
    }

    #[test]
    fn world_clocks_stand_just_before_the_clock() {
        use crate::config::BarModule::{Clock, StartButton, Telemetry};
        let zones = drawn_kinds(&lineup(&[StartButton], &[Telemetry, Clock]), 2, &[], None);
        assert_eq!(
            zones[2].1,
            [ModuleKind::Telemetry, ModuleKind::WorldClocks(2), ModuleKind::Clock]
        );
        let none = drawn_kinds(&lineup(&[StartButton], &[Telemetry]), 2, &[], None);
        assert_eq!(none[2].1, [ModuleKind::Telemetry], "no clock, no world clocks");
    }

    #[test]
    fn the_indicators_close_the_tray_group_just_before_the_status_cluster() {
        use crate::config::BarModule::{Bell, Clock, QuickSettings, Telemetry};
        use crate::ui::status::IndicatorKind::{Language, Microphone};
        let zones = drawn_kinds(&lineup(&[], &[Telemetry, QuickSettings, Clock, Bell]), 0, &[Microphone, Language], None);
        assert_eq!(
            zones[2].1,
            [
                ModuleKind::Telemetry,
                ModuleKind::Indicator(Microphone),
                ModuleKind::Indicator(Language),
                ModuleKind::QuickSettings,
                ModuleKind::Clock,
                ModuleKind::Bell,
            ]
        );
        let none = drawn_kinds(&lineup(&[], &[Telemetry, Clock]), 0, &[Microphone], None);
        assert_eq!(none[2].1, [ModuleKind::Telemetry, ModuleKind::Clock], "no status cluster, no indicators");
    }

    #[test]
    fn the_tray_draws_its_chevron_and_cells_where_it_is_written_and_nothing_while_empty() {
        use crate::config::BarModule::{Clock, QuickSettings, Telemetry, Tray};
        use crate::ui::status::IndicatorKind::Microphone;
        let written = lineup(&[], &[Telemetry, Tray, QuickSettings, Clock]);
        let zones = drawn_kinds(&written, 0, &[Microphone], Some(2));
        assert_eq!(
            zones[2].1,
            [
                ModuleKind::Telemetry,
                ModuleKind::TrayChevron,
                ModuleKind::TrayIcon(0),
                ModuleKind::TrayIcon(1),
                ModuleKind::Indicator(Microphone),
                ModuleKind::QuickSettings,
                ModuleKind::Clock,
            ],
            "the chevron, the icons, then Hexway's indicators close the tray group"
        );
        let hidden_only = drawn_kinds(&written, 0, &[], Some(0));
        assert_eq!(hidden_only[2].1, [ModuleKind::Telemetry, ModuleKind::TrayChevron, ModuleKind::QuickSettings, ModuleKind::Clock]);
        let empty = drawn_kinds(&written, 0, &[], None);
        assert_eq!(empty[2].1, [ModuleKind::Telemetry, ModuleKind::QuickSettings, ModuleKind::Clock]);
        let usual = drawn_kinds(&BarLineup::home(BarModules::of(&BarModule::ALL)), 0, &[], Some(1));
        assert_eq!(usual[2].1[1..3], [ModuleKind::TrayChevron, ModuleKind::TrayIcon(0)], "Main's tray sits after telemetry");
    }

    #[test]
    fn a_module_written_where_the_layout_cannot_hold_it_draws_home() {
        use crate::config::BarModule::{Clock, StartButton, Telemetry};
        let zones = drawn_kinds(&lineup(&[Clock, Telemetry], &[StartButton]), 0, &[], None);
        assert_eq!(zones[0].1, [ModuleKind::StartButton]);
        assert_eq!(zones[2].1, [ModuleKind::Clock, ModuleKind::Telemetry]);
        assert!(zones[1].1.is_empty());
    }
}
