//! What the registry reads, gathered from real settings: each chord comes
//! from its own setting, the tray gate from whether Hexway holds the tray,
//! and Hexspan's and Hexpick's chords twice, as the screen tools last read
//! them for registration and as the open Hexpick file holds them for a chord
//! being recorded.

// -- Crate Imports --
use super::entries::{LiveFacts, RoutineSource, ShortcutSources};
use super::holder::{Gate, holder_of, registrable};
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{
    ConfigFile, HexpickSettings, HotkeyChord, HotkeyKey, HotkeySetting, ScreenFacts, ThemeRules, resolve, store_from_text,
};
use crate::platform::PrintScreenOwner;
use crate::ui::HotkeyTarget;

const SCREENS: [ScreenFacts<'static>; 1] = [ScreenFacts {
    device_name: r"\\.\DISPLAY1",
    is_main: true,
    is_primary: true,
    bar: None,
}];

const SETTINGS: &str = "[start]\nhotkey = ctrl+shift+s\n[hives]\nput_back_hotkey = ctrl+shift+p\n\
                        [quiet]\nhotkey = ctrl+shift+q\n[tray]\nhotkey = ctrl+shift+t\n[history]\nhotkey = ctrl+shift+h\n\
                        [quick_ring]\nhotkey = ctrl+shift+j\n\
                        [hive.work]\nhotkey = ctrl+shift+w\n[hive_member.work.m]\nmatch_process = wt.exe\n\
                        [hive.music]\n[hive_member.music.m]\nmatch_process = spotify.exe\n\
                        [routine.ready]\nname = Ready\nhotkey = ctrl+shift+r\n\
                        [routine_step.ready.s1]\norder = 1\nkind = wait\nmilliseconds = 10\n\
                        [routine.broken]\nname = Broken\nhotkey = ctrl+shift+b\n\
                        [routine_step.broken.s1]\norder = 1\nkind = hive\n";

fn chord(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(letter) }
}

fn set(letter: u8) -> HotkeySetting {
    HotkeySetting::Chord(chord(letter))
}

#[test]
fn each_source_is_read_from_its_own_setting_and_the_screen_tools_twice() {
    let store = store_from_text(SETTINGS);
    let effective = resolve(store.look(), &ConfigFile::default(), &SCREENS, ThemeRules::UNCHECKED).settings;
    let mut hexpick = HexpickSettings::default();
    hexpick.ruler.hotkey = set(b'N');
    let live = LiveFacts {
        tray_held: false,
        measure: Some(chord(b'M')),
        pick: Some(chord(b'K')),
        snap: Some(chord(b'X')),
        print_screen: true,
        print_screen_owner: PrintScreenOwner::Free,
    };
    let sources = ShortcutSources::gather(&effective, &store, live, &hexpick);
    let expected = ShortcutSources {
        start: set(b'S'),
        put_back: set(b'P'),
        quiet: set(b'Q'),
        tray: set(b'T'),
        tray_held: false,
        history: set(b'H'),
        ring: set(b'J'),
        measure_registered: Some(chord(b'M')),
        pick_registered: Some(chord(b'K')),
        measure_stored: set(b'N'),
        pick_stored: HotkeySetting::Off,
        snap: Some(chord(b'X')),
        print_screen: true,
        print_screen_owner: PrintScreenOwner::Free,
        hives: vec![("work", set(b'W')), ("music", HotkeySetting::Off)],
        routines: vec![
            RoutineSource { id: "ready", hotkey: set(b'R'), usable: true },
            RoutineSource { id: "broken", hotkey: set(b'B'), usable: false },
        ],
    };
    assert_eq!(sources, expected);
    let asked: Vec<HotkeyUse> = registrable(&sources).into_iter().map(|(usage, _)| usage).collect();
    assert!(!asked.contains(&HotkeyUse::Tray), "the tray is not held");
    assert!(asked.contains(&HotkeyUse::History), "the history's has no gate");
    assert_eq!(holder_of(&sources, chord(b'H'), Gate::Live), Some(HotkeyTarget::History));
    assert!(asked.contains(&HotkeyUse::QuickRing), "nor has the ring's");
    assert_eq!(holder_of(&sources, chord(b'J'), Gate::Live), Some(HotkeyTarget::QuickRing));
    assert_eq!(holder_of(&sources, chord(b'T'), Gate::Bound), Some(HotkeyTarget::Tray));
    assert_eq!(holder_of(&sources, chord(b'M'), Gate::Live), Some(HotkeyTarget::Measure), "as the tool read it");
    assert_eq!(holder_of(&sources, chord(b'N'), Gate::Bound), Some(HotkeyTarget::Measure), "as the file holds it");
    let held = ShortcutSources::gather(&effective, &store, LiveFacts { tray_held: true, ..live }, &hexpick);
    assert!(held.tray_held);
    assert!(registrable(&held).contains(&(HotkeyUse::Tray, chord(b'T'))));
}

#[test]
fn hexsnap_s_chord_is_held_against_every_other_hotkey_and_its_refusal_names_it() {
    let store = store_from_text(SETTINGS);
    let effective = resolve(store.look(), &ConfigFile::default(), &SCREENS, ThemeRules::UNCHECKED).settings;
    let live = LiveFacts {
        tray_held: false,
        measure: None,
        pick: None,
        snap: Some(chord(b'X')),
        print_screen: false,
        print_screen_owner: PrintScreenOwner::Free,
    };
    let sources = ShortcutSources::gather(&effective, &store, live, &HexpickSettings::default());
    let owner = holder_of(&sources, chord(b'X'), Gate::Bound);
    assert_eq!(owner, Some(HotkeyTarget::Snap), "recording it for Pick, Start or a hive finds Hexsnap");
    let refusal = crate::ui::settings_copy::held_by(&HotkeyTarget::Snap, chord(b'X'), "");
    let words = refusal.render(crate::locale::Catalog::english());
    assert!(words.contains("Ctrl+Shift+X") && words.contains("Hexsnap"), "{words}");
    assert_eq!(holder_of(&sources, chord(b'Y'), Gate::Bound), None, "a free chord is no one's");
}
