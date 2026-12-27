//! The registry against the lookups it replaces, over a hand-made fixture and
//! many generated settings states, with every module added and with some:
//! registration asks for the same hotkeys in
//! the same order, and for Print Screen exactly when the reference does, a
//! chord being recorded names the same holder, of two entries naming one
//! chord the earlier is the one that registers, and Print Screen's switch
//! moves no chord.

// -- Crate Imports --
use super::entries::{RoutineSource, ShortcutSources, target_of};
use super::holder::{Gate, holder_of, registrable};
use super::oracle;
use super::switch::print_screen_entry;
use super::sync::sync_numbered;
use super::sync_tests::FakeHost;
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{EffectiveDock, HotkeyChord, HotkeyKey, HotkeySetting, Module, ModuleSet};
use crate::platform::PrintScreenOwner;
use crate::ui::HotkeyTarget;

const fn chord(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(letter) }
}

/// The chords the generated states share, so duplicates are common.
const POOL: [HotkeyChord; 3] = [chord(b'A'), chord(b'B'), chord(b'C')];
/// A chord nothing in any state holds.
const NOBODYS: HotkeyChord = chord(b'Z');
const HIVE_IDS: [&str; 3] = ["work", "music", "mail"];
const ROUTINE_IDS: [&str; 3] = ["morning", "evening", "night"];

/// A small xorshift: the same states on every run.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// Off for 0, else the pool's chord `index - 1`.
fn setting(index: usize) -> HotkeySetting {
    match index {
        0 => HotkeySetting::Off,
        index => HotkeySetting::Chord(POOL[index - 1]),
    }
}

/// Windows' screen capture for 0, else free.
fn owner(index: usize) -> PrintScreenOwner {
    if index == 0 { PrintScreenOwner::Windows } else { PrintScreenOwner::Free }
}

/// The modules the bits of `index` name.
pub(super) fn some_modules(index: usize) -> ModuleSet {
    let all = [Module::Hexpick, Module::Hexsnap, Module::Hexspan, Module::Hexboard];
    (0..4).filter(|bit| index & 1 << bit != 0).fold(ModuleSet::NONE, |set, bit| set.with(all[bit]))
}

fn chord_of(setting: HotkeySetting) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) => Some(chord),
        HotkeySetting::Off => None,
    }
}

fn generated(noise: &mut Noise) -> ShortcutSources<'static> {
    let mut any = || setting(noise.below(POOL.len() + 1));
    let (start, put_back, quiet, tray, history, ring, dock_step) = (any(), any(), any(), any(), any(), any(), any());
    let (measure_stored, pick_stored) = (any(), any());
    let (measure_read, pick_read) = (any(), any());
    let snap = chord_of(any());
    let (tray_held, docked) = (noise.below(2) == 0, noise.below(2) == 0);
    // Half the time the screen tools read what the file holds.
    let agree = noise.below(2) == 0;
    let hives = HIVE_IDS[..noise.below(HIVE_IDS.len() + 1)]
        .iter()
        .map(|id| (*id, setting(noise.below(POOL.len() + 1))))
        .collect();
    let routines = ROUTINE_IDS[..noise.below(ROUTINE_IDS.len() + 1)]
        .iter()
        .map(|id| RoutineSource { id, hotkey: setting(noise.below(POOL.len() + 1)), usable: noise.below(2) == 0 })
        .collect();
    ShortcutSources {
        modules: ModuleSet::ALL,
        start,
        put_back,
        quiet,
        tray,
        tray_held,
        history,
        ring,
        dock_step,
        docked,
        measure_registered: chord_of(if agree { measure_stored } else { measure_read }),
        pick_registered: chord_of(if agree { pick_stored } else { pick_read }),
        measure_stored,
        pick_stored,
        snap,
        print_screen: noise.below(2) == 0,
        print_screen_owner: owner(noise.below(2)),
        clipboard: setting(noise.below(POOL.len() + 1)),
        hives,
        routines,
    }
}

/// Every module added, Start at its default, every other kind bound, Print Screen's switch on
/// and the key free, three hives and two routines, one of which cannot run;
/// Quiet, a hive and the unusable routine share one chord, Pick shares
/// Start's, and Hexsnap shares the evening routine's. A dock shows while the
/// tray is held.
pub(super) fn fixture(tray_held: bool) -> ShortcutSources<'static> {
    let shared = HotkeySetting::Chord(chord(b'Q'));
    ShortcutSources {
        modules: ModuleSet::ALL,
        start: HotkeySetting::DEFAULT,
        put_back: HotkeySetting::Chord(chord(b'P')),
        quiet: shared,
        tray: HotkeySetting::Chord(chord(b'T')),
        tray_held,
        history: HotkeySetting::Chord(chord(b'H')),
        ring: HotkeySetting::Chord(chord(b'J')),
        dock_step: EffectiveDock::DEFAULT.step_hotkey,
        docked: tray_held,
        measure_registered: Some(chord(b'M')),
        pick_registered: Some(HotkeyChord::DEFAULT),
        measure_stored: HotkeySetting::Chord(chord(b'M')),
        pick_stored: HotkeySetting::DEFAULT,
        snap: Some(chord(b'E')),
        print_screen: true,
        print_screen_owner: PrintScreenOwner::Free,
        clipboard: HotkeySetting::Chord(chord(b'V')),
        hives: vec![("work", HotkeySetting::Chord(chord(b'W'))), ("music", shared), ("mail", HotkeySetting::Off)],
        routines: vec![
            RoutineSource { id: "morning", hotkey: shared, usable: false },
            RoutineSource { id: "evening", hotkey: HotkeySetting::Chord(chord(b'E')), usable: true },
        ],
    }
}

/// What registers of `wanted` through the hotkeys' sync, Windows granting
/// every chord: a clash with Start or an earlier hotkey is all that refuses.
fn registered(sources: &ShortcutSources, wanted: Vec<(HotkeyUse, HotkeyChord)>) -> Vec<(HotkeyUse, HotkeyChord)> {
    let mut host = FakeHost::default();
    sync_numbered(&mut host, wanted, chord_of(sources.start));
    host.held.into_iter().map(|held| (held.usage, held.chord)).collect()
}

/// Every check, for one state; the chords asked about are the pool's, the
/// state's own, and one nobody holds.
pub(super) fn assert_equivalent(sources: &ShortcutSources) {
    let wanted = oracle::wanted_hive_hotkeys(sources);
    assert_eq!(registrable(sources), wanted, "registration order in {sources:?}");
    assert_eq!(print_screen_entry(sources).live, oracle::wants_print_screen(sources), "Print Screen in {sources:?}");
    let mut chords: Vec<HotkeyChord> = POOL.into_iter().chain([NOBODYS, HotkeyChord::DEFAULT]).collect();
    chords.extend(wanted.iter().map(|(_, chord)| *chord));
    for chord in chords {
        assert_eq!(holder_of(sources, chord, Gate::Bound), oracle::owner_of(sources, chord), "{chord} in {sources:?}");
    }
    let held = registered(sources, registrable(sources));
    for (usage, chord) in &held {
        let first = wanted.iter().find(|(_, asked)| asked == chord).map(|(usage, _)| usage);
        assert_eq!(first, Some(usage), "the first to ask for {chord} keeps it");
        assert_eq!(holder_of(sources, *chord, Gate::Live), Some(target_of(usage)), "{chord} in {sources:?}");
    }
    if let Some(start) = chord_of(sources.start) {
        assert_eq!(holder_of(sources, start, Gate::Live), Some(HotkeyTarget::Start));
        assert!(held.iter().all(|(_, chord)| *chord != start), "nothing takes Start's chord");
    }
}

#[test]
fn the_fixture_registers_in_order_behind_both_gates() {
    for tray_held in [true, false] {
        assert_equivalent(&fixture(tray_held));
    }
    let shared = chord(b'Q');
    let held = [
        (HotkeyUse::PutBack, chord(b'P')),
        (HotkeyUse::Quiet, shared),
        (HotkeyUse::Tray, chord(b'T')),
        (HotkeyUse::History, chord(b'H')),
        (HotkeyUse::QuickRing, chord(b'J')),
        (HotkeyUse::Measure, chord(b'M')),
        (HotkeyUse::Pick, HotkeyChord::DEFAULT),
        (HotkeyUse::Snap, chord(b'E')),
        (HotkeyUse::Clipboard, chord(b'V')),
        (HotkeyUse::Hive("work".to_owned()), chord(b'W')),
        (HotkeyUse::Hive("music".to_owned()), shared),
        (HotkeyUse::Routine("evening".to_owned()), chord(b'E')),
        (HotkeyUse::DockStep, HotkeyChord { key: HotkeyKey::Space, ..chord(b'Z') }),
    ];
    assert_eq!(registrable(&fixture(true)), held, "the unusable routine and the unbound hive ask for nothing");
    let ungated: Vec<_> = held.iter().filter(|(usage, _)| !matches!(usage, HotkeyUse::Tray | HotkeyUse::DockStep)).cloned().collect();
    assert_eq!(registrable(&fixture(false)), ungated, "no tray, no panel, no dock, no step; the history's and the ring's chords have no gate");
}

#[test]
fn a_chord_being_recorded_names_the_first_holder_gates_or_not() {
    let sources = fixture(false);
    assert_eq!(holder_of(&sources, chord(b'H'), Gate::Live), Some(HotkeyTarget::History), "the history's has no gate");
    assert_eq!(holder_of(&sources, chord(b'T'), Gate::Bound), Some(HotkeyTarget::Tray), "bound, not registered");
    assert_eq!(holder_of(&sources, chord(b'T'), Gate::Live), None);
    assert_eq!(holder_of(&sources, chord(b'Q'), Gate::Bound), Some(HotkeyTarget::Quiet));
    assert_eq!(holder_of(&sources, HotkeyChord::DEFAULT, Gate::Bound), Some(HotkeyTarget::Start));
    assert_eq!(holder_of(&sources, NOBODYS, Gate::Bound), None);
    let only_unusable = ShortcutSources { quiet: HotkeySetting::Off, hives: Vec::new(), ..fixture(true) };
    let morning = Some(HotkeyTarget::Routine("morning".to_owned()));
    assert_eq!(holder_of(&only_unusable, chord(b'Q'), Gate::Bound), morning, "it cannot run, yet it holds it");
    assert_eq!(holder_of(&only_unusable, chord(b'Q'), Gate::Live), None);
}

#[test]
fn every_mix_of_hexways_own_chords_and_both_gates_agrees_with_the_old_lookups() {
    // Every combination of Start, put back, Quiet, the tray, one hive and one
    // routine, with both gates and every Print Screen switch and owner; the
    // screen tools' slots reuse those values.
    let options = POOL.len() + 1;
    let mut count = 0;
    for index in 0..options.pow(6) * 16 {
        let digit = |place: u32| setting(index / options.pow(place) % options);
        let flags = index / options.pow(6);
        let tools = setting(index % 3);
        let sources = ShortcutSources {
            modules: ModuleSet::ALL,
            start: digit(0),
            put_back: digit(1),
            quiet: digit(2),
            tray: digit(3),
            tray_held: flags & 1 == 0,
            // Follows the tray's and the hive's digits, so it meets each of their chords.
            history: setting((index / options.pow(3) + index / options.pow(4)) % options),
            // And put back's and the routine's.
            ring: setting((index / options + index / options.pow(5)) % options),
            dock_step: setting((index / options.pow(2) + index / options.pow(5)) % options),
            docked: flags & 2 != 0,
            measure_registered: chord_of(tools),
            pick_registered: chord_of(digit(1)),
            measure_stored: tools,
            pick_stored: digit(2),
            snap: chord_of(digit(3)),
            print_screen: flags & 4 == 0,
            print_screen_owner: owner(flags & 8),
            // Follows the hive's and the routine's digits.
            clipboard: setting((index / options.pow(4) + index / options.pow(5)) % options),
            hives: vec![("work", digit(4))],
            routines: vec![RoutineSource { id: "morning", hotkey: digit(5), usable: flags & 2 == 0 }],
        };
        assert_equivalent(&sources);
        // Out of step with the digits, so each set meets many mixes of them.
        assert_equivalent(&ShortcutSources { modules: some_modules(index / 7), ..sources });
        count += 1;
    }
    assert_eq!(count, 65_536);
}

#[test]
fn print_screens_switch_and_windows_option_move_no_chord() {
    let mut noise = Noise(0x5EED_C0FF_EE00_0002);
    let states: Vec<ShortcutSources> = [fixture(true), fixture(false)]
        .into_iter()
        .chain((0..2_000).map(|_| generated(&mut noise)))
        .collect();
    let chords: Vec<HotkeyChord> = POOL.into_iter().chain([NOBODYS, HotkeyChord::DEFAULT]).collect();
    for sources in &states {
        let owners = [PrintScreenOwner::Windows, PrintScreenOwner::Free];
        for (print_screen, print_screen_owner) in [false, true].into_iter().flat_map(|on| owners.map(|owner| (on, owner))) {
            let switched = ShortcutSources { print_screen, print_screen_owner, ..sources.clone() };
            assert_eq!(registrable(&switched), registrable(sources), "{switched:?}");
            for (chord, gate) in chords.iter().flat_map(|chord| [Gate::Live, Gate::Bound].map(|gate| (*chord, gate))) {
                assert_eq!(holder_of(&switched, chord, gate), holder_of(sources, chord, gate), "{chord} in {switched:?}");
            }
        }
    }
    let on = print_screen_entry(&fixture(true));
    assert!(on.live && on.inactive.is_none(), "on, and free");
    let held = print_screen_entry(&ShortcutSources { print_screen_owner: PrintScreenOwner::Windows, ..fixture(true) });
    assert_eq!((held.live, held.inactive), (false, Some(super::status::Inactive::HeldByWindows)));
}

#[test]
fn generated_states_with_many_hives_and_routines_agree_with_the_old_lookups() {
    let mut noise = Noise(0x5EED_C0FF_EE00_0001);
    for index in 0..20_000 {
        let sources = generated(&mut noise);
        assert_equivalent(&sources);
        assert_equivalent(&ShortcutSources { modules: some_modules(index), ..sources });
    }
}
