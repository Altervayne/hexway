//! Each finder over bars resolved from settings text, with the dock first and
//! with the top bar first, and over screens with one bar, where every finder
//! answers what a screen's only bar always did.

// -- Crate Imports --
use super::{
    BarSpec, ScreenPart, bar_screens, bar_showing, carry_orders, handle_showing, hive_host, main_or_first, main_showing, notice_part,
    dock_part,
    order_bars, part_showing, window_buttons,
};
use crate::app::windows::shared_order::{order_of, store_order};
use crate::config::{
    BarForm, BarModule, BarPart, ConfigFile, DockEdge, MediaPlace, ModuleSet, ScreenFacts, StartButtonSearch, ThemeRules, WindowButtons,
    reload_config_file, resolve, store_from_text,
};
use crate::platform::WindowHandle;
use crate::render::SurfaceOpacity;

const FIRST: &str = r"\\.\DISPLAY1";
const SECOND: &str = r"\\.\DISPLAY2";

struct Seen {
    handle: WindowHandle,
    device: &'static str,
    spec: BarSpec,
}

impl ScreenPart for Seen {
    fn handle(&self) -> WindowHandle {
        self.handle
    }

    fn device(&self) -> &str {
        self.device
    }

    fn spec(&self) -> &BarSpec {
        &self.spec
    }
}

/// The bars `config` gives two screens, the second being the main one.
fn seen(config: &str) -> Vec<Seen> {
    let config = match config {
        "" => ConfigFile::default(),
        text => reload_config_file(Some(text.as_bytes())).expect("the config reads"),
    };
    let facts = [FIRST, SECOND].map(|device_name| ScreenFacts {
        device_name,
        is_main: device_name == SECOND,
        is_primary: device_name == SECOND,
        bar: None,
    });
    let settings = resolve(store_from_text("").look(), &config, &facts, ThemeRules::UNCHECKED).settings;
    settings
        .bars
        .iter()
        .enumerate()
        .map(|(index, bar)| Seen {
            handle: WindowHandle::for_test(100 + index as isize),
            device: [FIRST, SECOND][bar.screen_index],
            spec: BarSpec::from_effective(bar, &settings, (true, ModuleSet::ALL)),
        })
        .collect()
}

/// The bars of `config` as built, and in the reverse order, as after the dock
/// was built again.
fn both_orders(config: &str) -> [Vec<Seen>; 2] {
    let mut turned = seen(config);
    turned.reverse();
    [seen(config), turned]
}

fn at(bars: &[Seen], index: usize) -> (&'static str, BarPart) {
    (bars[index].device, bars[index].spec.part)
}

const DOCKS: &str = "[look]\nform = dock\n";

#[test]
fn a_module_is_found_on_the_part_that_shows_it_whichever_comes_first() {
    for bars in both_orders(DOCKS) {
        assert_eq!(bars.len(), 4);
        for (module, part) in [
            (BarModule::StartButton, BarPart::Dock),
            (BarModule::Hives, BarPart::Dock),
            (BarModule::Windows, BarPart::Dock),
            (BarModule::Tray, BarPart::TopBar),
            (BarModule::Clock, BarPart::TopBar),
        ] {
            let main = main_showing(&bars, module).expect("the main screen has bars");
            assert_eq!(at(&bars, main), (SECOND, part), "{module:?}");
            let any = main_or_first(&bars).expect("bars");
            assert_eq!(part_showing(&bars, any, module), main, "{module:?}");
            let named = bar_showing(&bars, &SECOND.to_lowercase(), module);
            assert_eq!(named, Some(main), "{module:?}");
        }
        let start = bar_showing(&bars, FIRST, BarModule::StartButton).expect("the first screen has bars");
        assert_eq!(at(&bars, start), (FIRST, BarPart::Dock), "Start opens on the screen asked for");
    }
}

#[test]
fn a_part_is_found_from_either_part_of_its_own_screen() {
    for bars in both_orders(DOCKS) {
        for index in 0..bars.len() {
            let device = bars[index].device;
            assert_eq!(at(&bars, part_showing(&bars, index, BarModule::Windows)), (device, BarPart::Dock));
            assert_eq!(at(&bars, notice_part(&bars, index)), (device, BarPart::TopBar));
            let dock = dock_part(&bars, index).expect("a dock");
            assert_eq!(at(&bars, dock), (device, BarPart::Dock));
        }
    }
}

#[test]
fn a_screen_s_only_bar_answers_for_every_module_shown_or_not() {
    let minimal = format!("[{SECOND}]\nprofile = minimal\n");
    for config in ["", "[look]\nform = islands\n", &minimal] {
        for bars in both_orders(config) {
            assert_eq!(bars.len(), 2);
            let main = bars.iter().position(|bar| bar.spec.is_main);
            assert_eq!(main_or_first(&bars), main);
            for module in BarModule::ALL {
                assert_eq!(main_showing(&bars, module), main, "{config}: {module:?}");
                for index in 0..bars.len() {
                    assert_eq!(part_showing(&bars, index, module), index, "{config}: {module:?}");
                    assert_eq!(bar_showing(&bars, bars[index].device, module), Some(index));
                    assert_eq!(notice_part(&bars, index), index);
                    assert_eq!(dock_part(&bars, index), None);
                }
            }
        }
    }
}

#[test]
fn a_dock_beside_a_docked_screen_leaves_that_screen_s_finders_alone() {
    for bars in both_orders(&format!("[{SECOND}]\nform = dock\n")) {
        assert_eq!(bars.len(), 3);
        let other = bar_showing(&bars, FIRST, BarModule::Tray).expect("a bar");
        assert_eq!(at(&bars, other), (FIRST, BarPart::Whole), "never the tray of another screen");
        assert_eq!(at(&bars, notice_part(&bars, other)), (FIRST, BarPart::Whole));
    }
}

#[test]
fn no_bar_and_no_main_bar_are_said() {
    let none: [Seen; 0] = [];
    assert_eq!(main_or_first(&none), None);
    assert_eq!(notice_part(&none, 0), 0);
    let bars = seen(&format!("[{SECOND}]\nenabled = false\n"));
    assert_eq!(main_showing(&bars, BarModule::Windows), None);
    assert_eq!(main_or_first(&bars), Some(0));
    assert_eq!(bar_showing(&bars, SECOND, BarModule::StartButton), None);
}

#[test]
fn a_screen_with_two_bars_is_named_once() {
    assert_eq!(bar_screens(&seen(DOCKS)), [FIRST, SECOND]);
    assert_eq!(bar_screens(&seen("")), [FIRST, SECOND]);
}

#[test]
fn a_dock_shows_icons_and_every_other_bar_what_it_did() {
    let labels = WindowButtons::Labels;
    let of = |config: &str, part: BarPart| {
        let bars = seen(config);
        let bar = bars.iter().find(|bar| bar.spec.is_main && bar.spec.part == part).expect("a bar");
        window_buttons(&bar.spec, labels)
    };
    assert_eq!(of(DOCKS, BarPart::Dock), WindowButtons::Icons);
    assert_eq!(of("", BarPart::Whole), labels);
    assert_eq!(of(&format!("[{SECOND}]\nedge = left\n"), BarPart::Whole), WindowButtons::Icons);
    assert_eq!(of(&format!("[{SECOND}]\nedge = left\nwidth = wide\n"), BarPart::Whole), labels);
}

#[test]
fn a_part_s_spec_has_its_own_look_and_a_single_bar_s_the_person_s() {
    let look = "[media]\nplace = middle\n[look]\nform = ";
    let parts = seen(&format!("{look}dock\n"));
    let part = |part: BarPart| parts.iter().find(|bar| bar.spec.part == part).expect("a part").spec;
    for spec in [part(BarPart::Dock), part(BarPart::TopBar)] {
        assert_eq!((spec.start_search, spec.show_desktop), (StartButtonSearch::Off, false));
        assert_eq!(spec.media_place, MediaPlace::BarEnd);
    }
    assert_eq!((part(BarPart::Dock).form, part(BarPart::Dock).opacity()), (BarForm::Islands, SurfaceOpacity::Translucent));
    assert_eq!((part(BarPart::TopBar).form, part(BarPart::TopBar).edge), (BarForm::Docked, DockEdge::Top));
    assert_eq!((part(BarPart::Dock).band_thickness_logical, part(BarPart::TopBar).band_thickness_logical), (88.0, 32.0));
    let whole = seen(&format!("{look}docked\n"))[0].spec;
    assert_eq!((whole.start_search, whole.show_desktop), (StartButtonSearch::WhenRoom, true));
    assert_eq!(whole.media_place, MediaPlace::Middle);
}

#[test]
fn a_hive_made_from_a_top_bar_is_named_on_the_dock_of_its_screen() {
    // A secondary screen shows no hives, so both its parts stay themselves.
    for bars in both_orders(DOCKS) {
        for bar in bars.iter().filter(|bar| bar.device == SECOND) {
            let named = handle_showing(&bars, bar.handle, BarModule::Hives);
            let index = bars.iter().position(|other| other.handle == named).expect("a bar");
            assert_eq!(at(&bars, index), (bar.device, BarPart::Dock), "from {:?}", bar.spec.part);
        }
    }
    let bars = seen("");
    assert!(handle_showing(&bars, bars[0].handle, BarModule::Hives) == bars[0].handle);
    let gone = WindowHandle::for_test(7);
    assert!(handle_showing(&bars, gone, BarModule::Hives) == gone, "a bar that went changes nothing");
}

#[test]
fn a_top_bar_neither_holds_a_dragged_order_nor_answers_for_the_dock() {
    let shared = format!("{DOCKS}[window_list]\nscope = all_screens\n");
    for bars in both_orders(&shared) {
        let holders = order_bars(&bars);
        assert_eq!(holders.len(), 2, "the two docks");
        assert!(holders.iter().all(|bar| bar.shared));
        assert_eq!(holders.iter().filter(|bar| bar.main).count(), 1);
        let of = |part: BarPart, main: bool| {
            bars.iter().find(|bar| bar.spec.part == part && bar.spec.is_main == main).expect("a bar").handle
        };
        let mut orders = vec![(of(BarPart::TopBar, true), vec![9])];
        assert!(order_of(of(BarPart::Dock, true), &holders, &orders).is_empty(), "not the top bar's");
        store_order(of(BarPart::Dock, false), vec![2, 1], &holders, &mut orders);
        assert_eq!(order_of(of(BarPart::Dock, true), &holders, &orders), [2, 1]);
        assert_eq!(orders.iter().filter(|(bar, _)| *bar == of(BarPart::TopBar, true)).count(), 1, "untouched");
    }
}

#[test]
fn a_dragged_order_passes_to_the_bar_that_takes_its_place_on_its_screen() {
    let left = [WindowHandle::for_test(1), WindowHandle::for_test(2)];
    let gone = [(SECOND.to_owned(), left[0]), (FIRST.to_owned(), left[1])];
    for config in ["", DOCKS] {
        for bars in both_orders(config) {
            let heir = |device: &str| {
                bars[bar_showing(&bars, device, BarModule::Windows).expect("a bar")].handle
            };
            let mut orders = vec![(left[0], vec![3, 1, 2])];
            carry_orders(&gone, &bars, &mut orders);
            assert!(orders == [(heir(SECOND), vec![3, 1, 2])], "{config}: from docked to a dock and back");
            let mut kept = vec![(left[0], vec![3]), (heir(SECOND), vec![4])];
            carry_orders(&gone, &bars, &mut kept);
            assert!(kept[1] == (heir(SECOND), vec![4]), "a bar's own order stays");
        }
    }
}

#[test]
fn a_new_hive_is_named_where_hives_show_else_on_the_bar_asked_from() {
    let from = |bars: &[Seen], device: &str, part: BarPart| {
        let asked = bars.iter().find(|bar| bar.device == device && bar.spec.part == part).expect("that bar");
        let host = hive_host(bars, asked.handle);
        at(bars, bars.iter().position(|bar| bar.handle == host).expect("a bar"))
    };
    for bars in both_orders(DOCKS) {
        assert_eq!(from(&bars, SECOND, BarPart::TopBar), (SECOND, BarPart::Dock), "the dock below");
        assert_eq!(from(&bars, FIRST, BarPart::TopBar), (SECOND, BarPart::Dock), "a second screen's dock holds no hive");
    }
    let bare = format!("[{FIRST}]\nprofile = minimal\n");
    for bars in both_orders(&bare) {
        assert_eq!(from(&bars, FIRST, BarPart::Whole), (SECOND, BarPart::Whole), "the main screen shows them");
        assert_eq!(from(&bars, SECOND, BarPart::Whole), (SECOND, BarPart::Whole));
    }
    let none = format!("[{FIRST}]\nprofile = minimal\n[{SECOND}]\nprofile = minimal\n");
    for bars in both_orders(&none) {
        assert_eq!(from(&bars, FIRST, BarPart::Whole), (FIRST, BarPart::Whole), "no bar shows them");
    }
}

#[test]
fn start_in_the_corner_is_found_on_the_top_bar_of_every_dock_screen() {
    let corner = |config: &str| format!("{config}[dock]\nstart = corner\n");
    let mixed = format!("[{FIRST}]\nform = dock\n");
    for config in [corner(DOCKS), corner(&mixed)] {
        for bars in both_orders(&config) {
            for device in [FIRST, SECOND] {
                let index = bar_showing(&bars, device, BarModule::StartButton).expect("a bar there");
                let dock_screen = bars.iter().filter(|bar| bar.device == device).count() == 2;
                let part = if dock_screen { BarPart::TopBar } else { BarPart::Whole };
                assert_eq!(at(&bars, index), (device, part), "{config}");
            }
            let main = main_showing(&bars, BarModule::StartButton).expect("the main screen");
            assert!(bars[main].spec.lineup.contains(BarModule::StartButton), "{config}");
        }
    }
}
