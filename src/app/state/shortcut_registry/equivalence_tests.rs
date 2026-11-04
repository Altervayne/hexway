//! The registry against the lookups it replaces, over a hand-made fixture and
//! many generated settings states: registration asks for the same hotkeys in
//! the same order, a chord being recorded names the same holder, of two
//! entries naming one chord the earlier is the one that registers, and each
//! global row names the file its chord is committed to.

// -- Crate Imports --
use super::entries::{RoutineSource, ShortcutSources, target_of};
use super::holder::{Gate, holder_of, registrable};
use super::oracle;
use super::sync::sync_numbered;
use super::sync_tests::FakeHost;
use crate::app::state::hexpick_files::{SettingsFile, file_of};
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting};
use crate::shortcuts::{Binding, GLOBALS, GlobalShortcut, KeyFile};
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

fn chord_of(setting: HotkeySetting) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) => Some(chord),
        HotkeySetting::Off => None,
    }
}

fn generated(noise: &mut Noise) -> ShortcutSources<'static> {
    let mut any = || setting(noise.below(POOL.len() + 1));
    let (start, put_back, quiet, tray) = (any(), any(), any(), any());
    let (measure_stored, pick_stored) = (any(), any());
    let (measure_read, pick_read) = (any(), any());
    let tray_held = noise.below(2) == 0;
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
        start,
        put_back,
        quiet,
        tray,
        tray_held,
        measure_registered: chord_of(if agree { measure_stored } else { measure_read }),
        pick_registered: chord_of(if agree { pick_stored } else { pick_read }),
        measure_stored,
        pick_stored,
        hives,
        routines,
    }
}

/// Start at its default, every other kind bound, three hives and two
/// routines, one of which cannot run; Quiet, a hive and the unusable routine
/// share one chord, and Pick shares Start's.
fn fixture(tray_held: bool) -> ShortcutSources<'static> {
    let shared = HotkeySetting::Chord(chord(b'Q'));
    ShortcutSources {
        start: HotkeySetting::DEFAULT,
        put_back: HotkeySetting::Chord(chord(b'P')),
        quiet: shared,
        tray: HotkeySetting::Chord(chord(b'T')),
        tray_held,
        measure_registered: Some(chord(b'M')),
        pick_registered: Some(HotkeyChord::DEFAULT),
        measure_stored: HotkeySetting::Chord(chord(b'M')),
        pick_stored: HotkeySetting::DEFAULT,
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
fn assert_equivalent(sources: &ShortcutSources) {
    let wanted = oracle::wanted_hive_hotkeys(sources);
    assert_eq!(registrable(sources), wanted, "registration order in {sources:?}");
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
        (HotkeyUse::Measure, chord(b'M')),
        (HotkeyUse::Pick, HotkeyChord::DEFAULT),
        (HotkeyUse::Hive("work".to_owned()), chord(b'W')),
        (HotkeyUse::Hive("music".to_owned()), shared),
        (HotkeyUse::Routine("evening".to_owned()), chord(b'E')),
    ];
    assert_eq!(registrable(&fixture(true)), held, "the unusable routine and the unbound hive ask for nothing");
    let without_tray: Vec<_> = held.iter().filter(|(usage, _)| *usage != HotkeyUse::Tray).cloned().collect();
    assert_eq!(registrable(&fixture(false)), without_tray, "no tray, no panel");
}

#[test]
fn a_chord_being_recorded_names_the_first_holder_gates_or_not() {
    let sources = fixture(false);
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
    // routine, with both gates; the screen tools' slots reuse those values.
    let options = POOL.len() + 1;
    let mut count = 0;
    for index in 0..options.pow(6) * 4 {
        let digit = |place: u32| setting(index / options.pow(place) % options);
        let flags = index / options.pow(6);
        let tools = setting(index % 3);
        let sources = ShortcutSources {
            start: digit(0),
            put_back: digit(1),
            quiet: digit(2),
            tray: digit(3),
            tray_held: flags & 1 == 0,
            measure_registered: chord_of(tools),
            pick_registered: chord_of(digit(1)),
            measure_stored: tools,
            pick_stored: digit(2),
            hives: vec![("work", digit(4))],
            routines: vec![RoutineSource { id: "morning", hotkey: digit(5), usable: flags & 2 == 0 }],
        };
        assert_equivalent(&sources);
        count += 1;
    }
    assert_eq!(count, 16_384);
}

#[test]
fn generated_states_with_many_hives_and_routines_agree_with_the_old_lookups() {
    let mut noise = Noise(0x5EED_C0FF_EE00_0001);
    for _ in 0..20_000 {
        assert_equivalent(&generated(&mut noise));
    }
}

/// The global table's row for `target`. No arm is a wildcard, so a new
/// target does not compile until it is given a row.
fn row_of(target: &HotkeyTarget) -> GlobalShortcut {
    match target {
        HotkeyTarget::Start => GlobalShortcut::Start,
        HotkeyTarget::PutBack => GlobalShortcut::PutBack,
        HotkeyTarget::Quiet => GlobalShortcut::Quiet,
        HotkeyTarget::Tray => GlobalShortcut::Tray,
        HotkeyTarget::Measure => GlobalShortcut::Measure,
        HotkeyTarget::Pick => GlobalShortcut::Pick,
        HotkeyTarget::Hive(_) => GlobalShortcut::Hive,
        HotkeyTarget::Routine(_) => GlobalShortcut::Routine,
    }
}

fn every_target() -> [HotkeyTarget; 8] {
    [
        HotkeyTarget::Start,
        HotkeyTarget::PutBack,
        HotkeyTarget::Quiet,
        HotkeyTarget::Tray,
        HotkeyTarget::Measure,
        HotkeyTarget::Pick,
        HotkeyTarget::Hive("work".to_owned()),
        HotkeyTarget::Routine("morning".to_owned()),
    ]
}

#[test]
fn every_hotkey_target_has_one_global_row_and_every_row_a_target() {
    for target in every_target() {
        let rows = GLOBALS.iter().filter(|row| row.shortcut == row_of(&target)).count();
        assert_eq!(rows, 1, "{target:?}");
    }
    for row in &GLOBALS {
        assert!(every_target().iter().any(|target| row_of(target) == row.shortcut), "{} has no target", row.def.id);
    }
    let order: Vec<GlobalShortcut> = every_target().iter().map(row_of).collect();
    let rows: Vec<GlobalShortcut> = GLOBALS.iter().map(|row| row.shortcut).collect();
    assert_eq!(order, rows, "the entries come out in the table's order");
}

#[test]
fn each_global_rows_file_is_the_one_its_chord_is_committed_to() {
    for target in every_target() {
        let row = GLOBALS.iter().find(|row| row.shortcut == row_of(&target)).expect("every target has a row");
        let Binding::Rebindable(rebindable) = row.def.binding else {
            panic!("{} is rebindable", row.def.id);
        };
        let file = match rebindable.file {
            KeyFile::Hexway => SettingsFile::Hexway,
            KeyFile::Hexpick => SettingsFile::Hexpick,
        };
        assert_eq!(file, file_of(&target), "{}", row.def.id);
    }
}

#[test]
fn a_hotkey_heard_while_recording_is_for_the_row_the_old_dispatch_named() {
    let usages = [
        HotkeyUse::PutBack,
        HotkeyUse::Quiet,
        HotkeyUse::Tray,
        HotkeyUse::Measure,
        HotkeyUse::Pick,
        HotkeyUse::Hive("work".to_owned()),
        HotkeyUse::Routine("morning".to_owned()),
    ];
    for usage in usages {
        assert_eq!(Some(target_of(&usage)), oracle::recorded_target(Some(usage.clone())), "{usage:?}");
        assert_eq!(super::entries::usage_of(target_of(&usage)), Some(usage));
    }
    assert_eq!(super::entries::usage_of(HotkeyTarget::Start), None, "Start keeps its own registration");
}
