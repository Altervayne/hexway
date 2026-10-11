//! Whether Start can be reached with the bars as resolved, and the net that
//! keeps it reachable when nothing a person could be asked about decided
//! otherwise: a screen unplugged, a hand edit, a hotkey lost. With no Start
//! button the pointer can get to and no working hotkey, the main bar shows,
//! always visible on an edge the pointer can reach, with its Start button.
//! Nothing is written: the net shapes the effective settings alone. Pure.

// -- Crate Imports --
use super::bars::EffectiveBar;
use crate::config::docking::DockEdge;
use crate::config::screens::{BarModule, BarVisibility, ScreenBox, touching_screen};
use crate::config::start::HotkeySetting;

/// How Start can be reached, worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StartReach {
    Nowhere,
    /// Only through the Start hotkey.
    HotkeyOnly,
    /// Through a Start button the pointer can get to.
    Button,
}

/// What the resolver knows of the screens' places and the hotkey, for the
/// net: each screen's box and the edges its Windows taskbar holds, in the
/// screens' order.
#[derive(Clone, Copy, Debug)]
pub struct NetFacts<'a> {
    pub screens: &'a [ScreenBox],
    pub taskbar_edges: &'a [Vec<DockEdge>],
    /// Whether a Start hotkey is registered, or still being tried.
    pub hotkey_held: bool,
}

/// What the resolver knows beyond the connected screens.
#[derive(Clone, Copy, Debug, Default)]
pub struct BarContext<'a> {
    /// A bar record names main on a screen not connected now: the screen
    /// standing in for it shows the main bar's content until it returns.
    pub main_away: bool,
    /// The net's facts, or `None` to resolve without the net.
    pub net: Option<NetFacts<'a>>,
}

/// What the net did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartNet {
    /// Start is reachable through a button.
    #[default]
    Clear,
    /// Only the hotkey reaches Start; left as it is.
    HotkeyOnly,
    /// No way reached Start, so the bar on the screen at this place shows.
    ShowedMain(usize),
}

/// Whether the pointer can reach the Start button on one of `bars`, laid on
/// `screens`, whose taskbars hold `taskbar_edges`, screen by screen: a shown
/// bar with one that stays visible, or pops out on an edge the pointer can be
/// flung to. A bar asked to pop out on the taskbar's edge stays visible.
pub fn start_button_reachable(
    bars: &[EffectiveBar],
    screens: &[ScreenBox],
    taskbar_edges: &[Vec<DockEdge>],
) -> bool {
    bars.iter()
        .filter(|bar| bar.enabled && bar.lineup.contains(BarModule::StartButton))
        .any(|bar| {
            bar.pop_out.visibility == BarVisibility::Always
                || taskbar_edges
                    .get(bar.screen_index)
                    .is_some_and(|edges| edges.contains(&bar.edge))
                || touching_screen(screens, bar.screen_index, bar.edge).is_none()
        })
}

/// How Start can be reached with `bars` and the hotkey setting `hotkey`.
pub fn start_reach(bars: &[EffectiveBar], hotkey: HotkeySetting, facts: &NetFacts) -> StartReach {
    if start_button_reachable(bars, facts.screens, facts.taskbar_edges) {
        StartReach::Button
    } else if facts.hotkey_held && hotkey != HotkeySetting::Off {
        StartReach::HotkeyOnly
    } else {
        StartReach::Nowhere
    }
}

/// Catch `bars` when no way reaches Start: the main bar shows, always
/// visible with its Start button, on its edge unless that edge leads to
/// another screen, then on the first edge that does not.
pub(super) fn apply_net(
    bars: &mut [EffectiveBar],
    hotkey: HotkeySetting,
    facts: &NetFacts,
) -> StartNet {
    match start_reach(bars, hotkey, facts) {
        StartReach::Button => return StartNet::Clear,
        StartReach::HotkeyOnly => return StartNet::HotkeyOnly,
        StartReach::Nowhere => {}
    }
    let Some(index) = bars
        .iter()
        .position(|bar| bar.is_main)
        .or((!bars.is_empty()).then_some(0))
    else {
        return StartNet::Clear;
    };
    let open = |edge: DockEdge| touching_screen(facts.screens, index, edge).is_none();
    let bar = &mut bars[index];
    bar.enabled = true;
    bar.pop_out.visibility = BarVisibility::Always;
    bar.lineup = bar.lineup.with(BarModule::StartButton);
    if !open(bar.edge) {
        let edges = [
            DockEdge::DEFAULT,
            DockEdge::Top,
            DockEdge::Left,
            DockEdge::Right,
        ];
        bar.edge = edges
            .into_iter()
            .find(|edge| open(*edge))
            .unwrap_or(DockEdge::DEFAULT);
    }
    StartNet::ShowedMain(index)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarContext, NetFacts, StartNet, StartReach, start_button_reachable, start_reach};
    use crate::config::{
        BarLineup, BarModule, BarModules, BarProfile, BarVisibility, ConfigFile, DockEdge, EffectiveBar,
        HotkeySetting, LookLayer, ScreenBox, ScreenFacts, SettingsStore, reload_config_file,
        resolve, resolve_with, store_from_text,
    };

    fn bars(edges: [DockEdge; 2], visibility: BarVisibility) -> Vec<EffectiveBar> {
        let facts = [r"\.\DISPLAY1", r"\.\DISPLAY2"].map(|device_name| ScreenFacts {
            device_name,
            is_main: device_name.ends_with('1'),
            is_primary: device_name.ends_with('1'),
            bar: None,
        });
        let mut bars = resolve(
            &LookLayer::default(),
            &ConfigFile::default(),
            &facts,
            crate::config::ThemeRules::UNCHECKED,
        )
        .settings
        .screen_bars;
        for (bar, edge) in bars.iter_mut().zip(edges) {
            bar.edge = edge;
            bar.pop_out.visibility = visibility;
        }
        bars
    }

    const SCREENS: [ScreenBox; 2] = [
        ScreenBox {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        ScreenBox {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1080,
        },
    ];
    const NO_TASKBARS: [Vec<DockEdge>; 2] = [Vec::new(), Vec::new()];

    #[test]
    fn a_visible_bar_or_one_popped_out_on_an_outer_edge_is_reachable() {
        let visible = bars([DockEdge::Right, DockEdge::Left], BarVisibility::Always);
        assert!(start_button_reachable(&visible, &SCREENS, &NO_TASKBARS));
        let outer = bars([DockEdge::Bottom, DockEdge::Left], BarVisibility::PopOut);
        assert!(start_button_reachable(&outer, &SCREENS, &NO_TASKBARS));
    }

    #[test]
    fn bars_popped_out_on_inner_edges_alone_strand_the_pointer() {
        let inner = bars([DockEdge::Right, DockEdge::Left], BarVisibility::PopOut);
        assert!(!start_button_reachable(&inner, &SCREENS, &NO_TASKBARS));
        let held = [vec![DockEdge::Right], Vec::new()];
        assert!(
            start_button_reachable(&inner, &SCREENS, &held),
            "the taskbar keeps one visible"
        );
    }

    #[test]
    fn only_a_shown_bar_with_a_start_button_counts() {
        let mut off = bars([DockEdge::Bottom, DockEdge::Bottom], BarVisibility::Always);
        for bar in &mut off {
            bar.enabled = false;
        }
        assert!(
            !start_button_reachable(&off, &SCREENS, &NO_TASKBARS),
            "hidden bars"
        );
        let mut startless = bars([DockEdge::Bottom, DockEdge::Bottom], BarVisibility::Always);
        for bar in &mut startless {
            bar.lineup = BarLineup::home(BarModules::of(&[BarModule::Clock]));
        }
        assert!(
            !start_button_reachable(&startless, &SCREENS, &NO_TASKBARS),
            "no Start button"
        );
    }

    /// Both screens' bars from `store` and `config`, the screens' records
    /// being `aa` and `bb`; `only_first` leaves the second unplugged.
    fn resolved(
        store: &SettingsStore,
        config: &ConfigFile,
        only_first: bool,
        main_away: bool,
        hotkey_held: Option<bool>,
    ) -> (Vec<EffectiveBar>, StartNet) {
        let names = [r"\\.\DISPLAY1", r"\\.\DISPLAY2"];
        let count = if only_first { 1 } else { 2 };
        let facts: Vec<ScreenFacts> = (0..count)
            .map(|index| ScreenFacts {
                device_name: names[index],
                is_main: index == 0,
                is_primary: index == 0,
                bar: store
                    .bars()
                    .iter()
                    .find(|bar| bar.screen == ["aa", "bb"][index]),
            })
            .collect();
        let taskbars = vec![Vec::new(); count];
        let context = BarContext {
            main_away,
            net: hotkey_held.map(|hotkey_held| NetFacts {
                screens: &SCREENS[..count],
                taskbar_edges: &taskbars,
                hotkey_held,
            }),
        };
        let resolved = resolve_with(store.look(), config, &facts, context, crate::config::ThemeRules::UNCHECKED);
        (resolved.settings.screen_bars, resolved.net)
    }

    fn reach_of(bars: &[EffectiveBar], count: usize, hotkey_held: bool) -> StartReach {
        let taskbars = vec![Vec::new(); count];
        let facts = NetFacts {
            screens: &SCREENS[..count],
            taskbar_edges: &taskbars,
            hotkey_held,
        };
        start_reach(bars, HotkeySetting::DEFAULT, &facts)
    }

    const MAIN_AWAY: &str = "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
                             [bar.b1]\nscreen = screen.aa\nprofile = minimal\n\
                             [bar.b2]\nscreen = screen.bb\nprofile = main\n";

    #[test]
    fn the_screen_standing_in_for_main_shows_mains_content_until_it_returns() {
        let store = store_from_text(MAIN_AWAY);
        let config = ConfigFile::default();
        let (both, _) = resolved(&store, &config, false, false, None);
        assert!(both[1].is_main && both[0].profile == BarProfile::Minimal);
        let (alone, net) = resolved(&store, &config, true, true, Some(false));
        assert_eq!(
            alone[0].profile,
            BarProfile::Main,
            "the stand-in shows main's content"
        );
        assert!(alone[0].lineup.contains(BarModule::StartButton));
        assert_eq!(net, StartNet::Clear, "no net needed");
        let (unaware, _) = resolve_free(&store, &config);
        assert!(
            !unaware[0].lineup.contains(BarModule::StartButton),
            "it writes nothing"
        );
        assert_eq!(store.bars()[0].keys.profile, Some(BarProfile::Minimal));
    }

    fn resolve_free(store: &SettingsStore, config: &ConfigFile) -> (Vec<EffectiveBar>, StartNet) {
        resolved(store, config, true, false, None)
    }

    #[test]
    fn a_hand_edit_leaving_no_way_to_start_shows_the_main_bar() {
        let config = reload_config_file(Some(
            b"[\\\\.\\DISPLAY2]\nenabled = false\n[\\\\.\\DISPLAY1]\nedge = right\nvisibility = pop_out\n",
        ))
        .expect("reads");
        let store = store_from_text("");
        let (bars, _) = resolved(&store, &config, false, false, None);
        assert_eq!(reach_of(&bars, 2, false), StartReach::Nowhere);
        let (held, net) = resolved(&store, &config, false, false, Some(true));
        assert_eq!(net, StartNet::HotkeyOnly, "the hotkey still opens Start");
        assert_eq!(held, bars, "left as it is");
        let (caught, net) = resolved(&store, &config, false, false, Some(false));
        assert_eq!(net, StartNet::ShowedMain(0));
        assert_eq!(caught[0].pop_out.visibility, BarVisibility::Always);
        assert_eq!(
            caught[0].edge,
            DockEdge::Bottom,
            "off the edge between the screens"
        );
        assert_eq!(reach_of(&caught, 2, false), StartReach::Button);
    }

    #[test]
    fn unplugging_the_only_start_screen_or_losing_the_hotkey_is_caught() {
        let store = store_from_text(
            "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
             [bar.b1]\nscreen = screen.aa\nprofile = minimal\n\
             [bar.b2]\nscreen = screen.bb\nprofile = secondary\n",
        );
        let config = ConfigFile::default();
        let (both, net) = resolved(&store, &config, false, false, Some(false));
        assert_eq!(
            (reach_of(&both, 2, false), net),
            (StartReach::Button, StartNet::Clear)
        );
        let (alone, net) = resolved(&store, &config, true, false, Some(true));
        assert_eq!(net, StartNet::HotkeyOnly, "the hotkey reaches Start");
        assert!(!alone[0].lineup.contains(BarModule::StartButton));
        let (lost, net) = resolved(&store, &config, true, false, Some(false));
        assert_eq!(net, StartNet::ShowedMain(0), "the hotkey lost too");
        assert!(lost[0].enabled && lost[0].lineup.contains(BarModule::StartButton));
    }
}
