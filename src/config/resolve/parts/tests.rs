//! What each form makes of the screens' bars, resolved from settings text.

// -- Crate Imports --
use super::BarPart;
use crate::config::docking::DockEdge;
use crate::config::look::BarForm;
use crate::config::resolve::{BarContext, NetFacts, Resolved, ScreenFacts, StartNet, ThemeRules, resolve_with};
use crate::config::screens::{BarModule, BarVisibility, IslandsReveal, ScreenBox};
use crate::config::windows::BarAlignment;
use crate::config::{ConfigFile, EffectiveBar, reload_config_file, store_from_text};

const FIRST: &str = r"\\.\DISPLAY1";
const SECOND: &str = r"\\.\DISPLAY2";

fn side_by_side(left: i32) -> ScreenBox {
    ScreenBox { left, top: 0, right: left + 1920, bottom: 1080 }
}

/// `settings` and `config` resolved for `count` screens, the first being the
/// main one, their records `aa` and `bb`; with the net when `net` asks.
fn resolved(settings: &str, config: &str, count: usize, net: bool) -> Resolved {
    let store = store_from_text(settings);
    let config = if config.is_empty() {
        ConfigFile::default()
    } else {
        reload_config_file(Some(config.as_bytes())).expect("the config reads")
    };
    let facts: Vec<ScreenFacts> = (0..count)
        .map(|index| ScreenFacts {
            device_name: [FIRST, SECOND][index],
            is_main: index == 0,
            is_primary: index == 0,
            bar: store.bars().iter().find(|bar| bar.screen == ["aa", "bb"][index]),
        })
        .collect();
    let screens = [side_by_side(0), side_by_side(1920)];
    let taskbars = vec![Vec::new(); count];
    let context = BarContext {
        net: net.then_some(NetFacts {
            screens: &screens[..count],
            taskbar_edges: &taskbars,
            hotkey_held: false,
            status_net: true,
        }),
        ..BarContext::default()
    };
    resolve_with(store.look(), &config, &facts, context, ThemeRules::UNCHECKED)
}

fn bars(settings: &str, count: usize) -> Vec<EffectiveBar> {
    resolved(settings, "", count, false).settings.bars
}

fn modules(bar: &EffectiveBar) -> Vec<BarModule> {
    BarModule::ALL.into_iter().filter(|module| bar.lineup.contains(*module)).collect()
}

/// `[look] form = dock` with a `[bar]` record of `keys` for the first screen.
fn dock_with(keys: &str) -> String {
    format!("[look]\nform = dock\n[screen.aa]\ndevice_path = path0\n[bar.b1]\nscreen = screen.aa\n{keys}\n")
}

#[test]
fn default_settings_show_exactly_the_screens_bars() {
    let settings = resolved("", "", 2, false).settings;
    assert_eq!(settings.bars, settings.screen_bars);
    assert_eq!(settings.bars.len(), 2);
    for bar in &settings.bars {
        assert_eq!((bar.part, bar.form, bar.edge), (BarPart::Whole, BarForm::Docked, DockEdge::Bottom));
    }
}

#[test]
fn docked_and_islands_come_out_as_they_went_in() {
    for form in ["docked", "islands"] {
        let text = format!(
            "[look]\nform = {form}\nthickness = 40\n[screen.aa]\ndevice_path = path0\n\
             [bar.b1]\nscreen = screen.aa\nedge = left\nwidth = wide\nvisibility = pop_out\n"
        );
        let settings = resolved(&text, "", 2, false).settings;
        assert_eq!(settings.bars, settings.screen_bars, "{form}");
        assert_eq!(settings.bars[0].edge, DockEdge::Left, "{form}");
        assert_eq!(settings.bars[0].pop_out.visibility, BarVisibility::PopOut, "{form}");
        assert!(settings.bars.iter().all(|bar| bar.part == BarPart::Whole), "{form}");
    }
}

#[test]
fn a_dock_form_screen_shows_a_dock_at_the_bottom_and_a_top_bar() {
    let settings = resolved("[look]\nform = dock\n", "", 1, false).settings;
    assert_eq!(settings.screen_bars.len(), 1, "one bar per screen for the settings");
    assert_eq!(settings.screen_bars[0].form, BarForm::Dock);
    let [dock, top] = settings.bars[..] else {
        panic!("two bars: {:?}", settings.bars);
    };
    assert_eq!((dock.part, dock.edge, dock.form), (BarPart::Dock, DockEdge::Bottom, BarForm::Islands));
    assert_eq!((dock.thickness_logical_pixels, dock.alignment), (88.0, BarAlignment::Centred));
    assert_eq!((top.part, top.edge, top.form), (BarPart::TopBar, DockEdge::Top, BarForm::Docked));
    assert_eq!((top.thickness_logical_pixels, top.alignment), (32.0, BarAlignment::Left));
    assert_eq!((dock.screen_index, top.screen_index), (0, 0));
    assert!(dock.is_main && top.is_main);
    assert_eq!(modules(&dock), [BarModule::StartButton, BarModule::Hives, BarModule::Windows]);
}

#[test]
fn every_module_of_every_content_lands_in_one_part_once() {
    let custom = "profile = custom\nstart = clock, windows\ncenter = start_button\nend = hives, media, bell";
    for keys in ["profile = main", "profile = secondary", "profile = minimal", custom] {
        let settings = resolved(&dock_with(keys), "", 1, false).settings;
        let whole = settings.screen_bars[0].lineup;
        let parts = &settings.bars;
        assert_eq!(parts.len(), 2, "{keys}");
        for module in BarModule::ALL {
            let places = parts.iter().filter(|bar| bar.lineup.contains(module)).count();
            assert_eq!(places, usize::from(whole.contains(module)), "{keys}: {module:?}");
        }
    }
}

#[test]
fn a_part_keeps_each_module_in_its_zone_and_order() {
    let parts = bars(&dock_with("profile = custom\nstart = clock, windows\ncenter = start_button\nend = bell, media, tray"), 1);
    let order = |zone: &crate::config::screens::BarLineup| {
        [zone.start, zone.center, zone.end].map(|zone| zone.iter().map(BarModule::token).collect::<Vec<_>>().join(" "))
    };
    assert_eq!(order(&parts[0].lineup), ["windows", "start_button", ""]);
    assert_eq!(order(&parts[1].lineup), ["clock", "", "bell media tray"]);
}

#[test]
fn an_empty_dock_is_left_out_and_the_top_bar_never_is() {
    let clock_only = bars(&dock_with("profile = custom\nstart = none\ncenter = none\nend = clock"), 1);
    assert_eq!(clock_only.iter().map(|bar| bar.part).collect::<Vec<_>>(), [BarPart::TopBar]);
    let apps_only = bars(&dock_with("profile = custom\nstart = windows\ncenter = none\nend = none"), 1);
    assert_eq!(apps_only.iter().map(|bar| bar.part).collect::<Vec<_>>(), [BarPart::Dock, BarPart::TopBar]);
}

#[test]
fn a_dock_ignores_the_edge_size_alignment_and_visibility_written_for_its_screen() {
    let written = bars(&dock_with("edge = left\nthickness = 40\nwidth = wide\nalignment = left\nvisibility = pop_out"), 1);
    let plain = bars("[look]\nform = dock\n", 1);
    assert_eq!(written.len(), 2);
    for (written, plain) in written.iter().zip(&plain) {
        assert_eq!(EffectiveBar { recorded: false, ..*written }, *plain);
    }
}

#[test]
fn a_dock_form_screen_keeps_the_edge_its_keys_give_and_shows_at_the_bottom() {
    // The second screen has no record: it takes the main bar's edge.
    let settings = resolved(&dock_with("edge = left"), "", 2, true).settings;
    for whole in &settings.screen_bars {
        assert_eq!((whole.edge, whole.shown_edge()), (DockEdge::Left, DockEdge::Bottom));
    }
    let shown: Vec<DockEdge> = settings.bars.iter().map(|bar| bar.edge).collect();
    assert_eq!(shown, [DockEdge::Bottom, DockEdge::Top, DockEdge::Bottom, DockEdge::Top]);
}

#[test]
fn screens_may_differ_and_a_screen_turned_off_shows_neither_part() {
    let config = format!("[{SECOND}]\nform = dock\n");
    let mixed = resolved("", &config, 2, false).settings.bars;
    let seen: Vec<(usize, BarPart)> = mixed.iter().map(|bar| (bar.screen_index, bar.part)).collect();
    assert_eq!(seen, [(0, BarPart::Whole), (1, BarPart::Dock), (1, BarPart::TopBar)]);
    let config = format!("[{SECOND}]\nform = dock\nenabled = false\n");
    let off = resolved("", &config, 2, false).settings.bars;
    assert_eq!(off.iter().map(|bar| bar.screen_index).collect::<Vec<_>>(), [0]);
}

#[test]
fn the_net_shows_a_dock_form_main_bar_and_never_moves_it() {
    // Another screen below leaves no way off the bottom edge.
    let store = store_from_text("");
    let facts = [FIRST, SECOND].map(|device_name| ScreenFacts {
        device_name,
        is_main: device_name == FIRST,
        is_primary: device_name == FIRST,
        bar: None,
    });
    let screens = [side_by_side(0), ScreenBox { left: 0, top: 1080, right: 1920, bottom: 2160 }];
    let taskbars = [Vec::new(), Vec::new()];
    let context = BarContext {
        net: Some(NetFacts { screens: &screens, taskbar_edges: &taskbars, hotkey_held: false, status_net: true }),
        ..BarContext::default()
    };
    let net_of = |form: &str| {
        let config = format!(
            "[{FIRST}]\nform = {form}\nprofile = custom\nend = clock\n[{SECOND}]\nenabled = false\n"
        );
        let config = reload_config_file(Some(config.as_bytes())).expect("the config reads");
        resolve_with(store.look(), &config, &facts, context, ThemeRules::UNCHECKED)
    };
    let docked = net_of("docked");
    assert_eq!(docked.net, StartNet::ShowedMain(0));
    assert_ne!(docked.settings.screen_bars[0].edge, DockEdge::Bottom, "a single bar leaves the shared edge");
    let dock = net_of("dock");
    assert_eq!(dock.net, StartNet::ShowedMain(0));
    assert_eq!(dock.settings.screen_bars[0].edge, DockEdge::Bottom);
    let parts: Vec<(BarPart, DockEdge)> = dock.settings.bars.iter().map(|bar| (bar.part, bar.edge)).collect();
    assert_eq!(parts, [(BarPart::Dock, DockEdge::Bottom), (BarPart::TopBar, DockEdge::Top)]);
    assert!(dock.settings.bars[0].lineup.contains(BarModule::StartButton), "Start is back, on the dock");
}

#[test]
fn a_pop_out_asked_for_in_dock_form_leaves_start_and_the_tray_in_reach() {
    let settings = dock_with("edge = right\nvisibility = pop_out");
    assert_eq!(resolved(&settings, "", 2, true).net, StartNet::Clear);
}

/// The dock part's visibility and what the net did, for `settings` with a
/// screen below when `below`.
fn dock_visibility(settings: &str, below: bool, hotkey_held: bool) -> (Option<BarVisibility>, StartNet) {
    let store = store_from_text(settings);
    let facts = [FIRST, SECOND].map(|device_name| ScreenFacts {
        device_name,
        is_main: device_name == FIRST,
        is_primary: device_name == FIRST,
        bar: None,
    });
    let second = if below { ScreenBox { left: 0, top: 1080, right: 1920, bottom: 2160 } } else { side_by_side(1920) };
    let screens = [side_by_side(0), second];
    let taskbars = [Vec::new(), Vec::new()];
    let context = BarContext {
        net: Some(NetFacts { screens: &screens, taskbar_edges: &taskbars, hotkey_held, status_net: true }),
        ..BarContext::default()
    };
    let config = reload_config_file(Some(format!("[{SECOND}]\nenabled = false\n").as_bytes())).expect("reads");
    let resolved = resolve_with(store.look(), &config, &facts, context, ThemeRules::UNCHECKED);
    let of = |part| resolved.settings.bars.iter().find(|bar| bar.part == part).map(|bar| bar.pop_out.visibility);
    assert_eq!(of(BarPart::TopBar), Some(BarVisibility::Always), "the top bar never leaves");
    assert_eq!(resolved.settings.screen_bars[0].pop_out.visibility, BarVisibility::Always);
    (of(BarPart::Dock), resolved.net)
}

#[test]
fn the_dock_alone_comes_and_goes_as_making_room_says() {
    for (room, visibility) in [
        ("", BarVisibility::PopOut),
        ("room = moves_aside\n", BarVisibility::PopOut),
        ("room = always_hides\n", BarVisibility::PopOut),
        ("room = spreads_out\n", BarVisibility::Always),
        ("room = stays\n", BarVisibility::Always),
    ] {
        let settings = format!("[look]\nform = dock\n[dock]\n{room}");
        assert_eq!(dock_visibility(&settings, false, false), (Some(visibility), StartNet::Clear), "{room}");
    }
    let bars = bars(&dock_with("visibility = always\nislands_reveal = each\nkeep_status_visible = on\nhide_delay_ms = 900"), 1);
    let pop_out = bars[0].pop_out;
    assert_eq!((pop_out.islands_reveal, pop_out.keep_status_visible, pop_out.hide_delay_ms), (IslandsReveal::Together, false, 900));
}

#[test]
fn a_dock_that_spreads_out_keeps_the_strip_of_its_bar_and_any_other_that_of_its_plate() {
    for (room, thickness) in [("moves_aside", 88.0), ("spreads_out", 71.0), ("stays", 88.0), ("always_hides", 88.0)] {
        let bars = bars(&format!("[look]\nform = dock\n[dock]\nroom = {room}\n"), 1);
        let of = |part| bars.iter().find(|bar| bar.part == part).map(|bar| bar.thickness_logical_pixels);
        assert_eq!((of(BarPart::Dock), of(BarPart::TopBar)), (Some(thickness), Some(32.0)), "{room}");
    }
}

#[test]
fn a_dock_that_alone_holds_start_stays_out_where_the_edge_leads_to_another_screen() {
    let settings = |start: &str| format!("[look]\nform = dock\n[dock]\nstart = {start}\nroom = always_hides\n");
    assert_eq!(dock_visibility(&settings("dock"), true, false), (Some(BarVisibility::Always), StartNet::ShowedMain(0)));
    assert_eq!(dock_visibility(&settings("dock"), true, true), (Some(BarVisibility::PopOut), StartNet::HotkeyOnly));
    assert_eq!(dock_visibility(&settings("corner"), true, false), (Some(BarVisibility::PopOut), StartNet::Clear), "the top bar has it");
}

#[test]
fn start_stands_in_the_part_the_dock_key_names() {
    for (value, holder) in [("dock", BarPart::Dock), ("corner", BarPart::TopBar), ("middle", BarPart::Dock)] {
        let settings = resolved(&format!("[look]\nform = dock\n[dock]\nstart = {value}\n"), "", 2, false).settings;
        for bar in &settings.bars {
            assert_eq!(bar.lineup.contains(BarModule::StartButton), bar.part == holder, "{value}: {:?}", bar.part);
        }
        assert!(settings.screen_bars.iter().all(|bar| bar.lineup.contains(BarModule::StartButton)), "{value}");
    }
    let whole = resolved("[dock]\nstart = corner\n", "", 1, false).settings;
    assert_eq!(whole.bars, whole.screen_bars, "a single bar has no corner to move to");
}

#[test]
fn start_in_the_corner_leaves_a_dock_with_nothing_else_out_and_the_net_uses_the_top_bar() {
    let corner = |keys: &str| format!("{}[dock]\nstart = corner\n", dock_with(keys));
    let alone = bars(&corner("profile = custom\nstart = start_button\ncenter = none\nend = clock"), 1);
    assert_eq!(alone.iter().map(|bar| bar.part).collect::<Vec<_>>(), [BarPart::TopBar]);
    let caught = resolved(&corner("profile = custom\nstart = windows\ncenter = none\nend = none"), "", 1, true);
    assert_eq!(caught.net, StartNet::ShowedMain(0));
    let top = caught.settings.bars.iter().find(|bar| bar.part == BarPart::TopBar).expect("a top bar");
    assert!(top.lineup.contains(BarModule::StartButton));
}
