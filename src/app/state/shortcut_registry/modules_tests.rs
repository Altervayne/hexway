//! A module that is not added has no shortcut: no entry, no registration, no
//! clash, no line on the Keyboard page, and Print Screen left to Windows
//! unwatched, while its settings keep what the person chose. Added again, its
//! chord is back; one given away meanwhile goes to the earlier of the two in
//! the registration order, and the other says who has it.

// -- Crate Imports --
use super::entries::{ShortcutSources, entries};
use super::equivalence_tests::{assert_equivalent, fixture, some_modules};
use super::holder::{Gate, holder_of, registrable};
use super::shortcut_rows::{WinTaken, shortcut_lines};
use super::status::RefusalBook;
use super::switch::{SwitchEntry, print_screen_entry};
use super::taken::{Taken, taken};
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting, Module, ModuleSet};
use crate::platform::PrintScreenOwner;
use crate::shortcuts::{SURFACE_KEYS, Scope, Surface};
use crate::ui::{Holder, HotkeyTarget, LineSource, LineState, ListGroup, ShortcutLine};

const fn chord(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(letter) }
}

/// The modules with a shortcut of their own, and the letter each one's
/// chord has here.
const TOOLS: [(Module, HotkeyTarget, HotkeyUse, ListGroup, u8); 4] = [
    (Module::Hexspan, HotkeyTarget::Measure, HotkeyUse::Measure, ListGroup::Hexspan, b'M'),
    (Module::Hexpick, HotkeyTarget::Pick, HotkeyUse::Pick, ListGroup::Hexpick, b'K'),
    (Module::Hexsnap, HotkeyTarget::Snap, HotkeyUse::Snap, ListGroup::Hexsnap, b'X'),
    (Module::Hexboard, HotkeyTarget::Clipboard, HotkeyUse::Clipboard, ListGroup::Hexboard, b'V'),
];

/// Every module's shortcut set to a chord of its own, and `modules` added.
fn sources(modules: ModuleSet) -> ShortcutSources<'static> {
    ShortcutSources {
        modules,
        pick_registered: Some(chord(b'K')),
        pick_stored: HotkeySetting::Chord(chord(b'K')),
        snap: Some(chord(b'X')),
        ..fixture(true)
    }
}

fn work() -> HotkeyTarget {
    HotkeyTarget::Hive("work".to_owned())
}

/// The same, and the hive "work" has `letter`'s chord.
fn given_to_the_hive(modules: ModuleSet, letter: u8) -> ShortcutSources<'static> {
    ShortcutSources { hives: vec![("work", HotkeySetting::Chord(chord(letter)))], ..sources(modules) }
}

fn lines(sources: &ShortcutSources) -> Vec<ShortcutLine> {
    let taken = WinTaken { tap: true, chords: true, clipboard: true };
    shortcut_lines(sources, &RefusalBook::default(), (false, taken), &|_| "Work".to_owned())
}

fn state_of(sources: &ShortcutSources, target: &HotkeyTarget) -> Option<LineState> {
    lines(sources).into_iter().find(|line| line.target() == Some(target)).map(|line| line.state)
}

#[test]
fn a_module_not_added_has_no_entry_registers_nothing_and_holds_no_chord() {
    for (module, target, usage, _, letter) in TOOLS {
        let without = sources(ModuleSet::ALL.without(module));
        assert!(entries(&without).iter().all(|entry| entry.target != target), "{module:?}");
        assert!(registrable(&without).iter().all(|(asked, held)| *asked != usage && *held != chord(letter)), "{module:?}");
        for gate in [Gate::Live, Gate::Bound] {
            assert_eq!(holder_of(&without, chord(letter), gate), None, "{module:?}, {gate:?}");
        }
        let every = registrable(&sources(ModuleSet::ALL));
        let others: Vec<_> = every.iter().filter(|(asked, _)| *asked != usage).cloned().collect();
        assert_eq!(registrable(&without), others, "every other shortcut stands as before");
        assert_eq!(every.len(), others.len() + 1, "back with the module, as it was left");
        assert_eq!(holder_of(&sources(ModuleSet::ALL), chord(letter), Gate::Bound), Some(target));
    }
}

#[test]
fn the_history_s_shortcut_is_there_with_any_module_that_keeps_one() {
    let has = |modules| holder_of(&sources(modules), chord(b'H'), Gate::Bound) == Some(HotkeyTarget::History);
    for index in 0..16 {
        let modules = some_modules(index);
        assert_eq!(has(modules), modules.shares(ModuleSet::WITH_HISTORY), "{modules:?}");
        assert_equivalent(&sources(modules));
    }
}

#[test]
fn a_missing_module_s_chord_works_for_a_hive_and_is_said_to_clash_once_it_is_back() {
    for (module, target, usage, _, letter) in TOOLS {
        let held = HotkeyUse::Hive("work".to_owned());
        let without = given_to_the_hive(ModuleSet::ALL.without(module), letter);
        assert_eq!(holder_of(&without, chord(letter), Gate::Bound), Some(work()));
        assert!(registrable(&without).contains(&(held, chord(letter))));
        assert_eq!(state_of(&without, &work()), Some(LineState::Working), "{module:?}");

        // The module's shortcut comes first in the order, so it has the chord.
        let back = given_to_the_hive(ModuleSet::ALL, letter);
        let first = registrable(&back).into_iter().find(|(_, asked)| *asked == chord(letter));
        assert_eq!(first, Some((usage, chord(letter))));
        let holder = |target, name: Option<&str>| Holder { target, name: name.map(str::to_owned) };
        assert_eq!(state_of(&back, &target), Some(LineState::ClashKept(holder(work(), Some("Work")))));
        let lost = LineState::ClashLost { other: holder(target, None), chord: chord(letter) };
        assert_eq!(state_of(&back, &work()), Some(lost));
    }
}

#[test]
fn a_chord_given_to_quiet_meanwhile_stays_with_it_and_the_module_back_says_so() {
    for (module, target, usage, _, letter) in TOOLS {
        let given = |modules| ShortcutSources { quiet: HotkeySetting::Chord(chord(letter)), ..sources(modules) };
        assert_eq!(state_of(&given(ModuleSet::ALL.without(module)), &HotkeyTarget::Quiet), Some(LineState::Working));
        let back = given(ModuleSet::ALL);
        let first = registrable(&back).into_iter().find(|(_, asked)| *asked == chord(letter));
        assert_ne!(first.map(|(asked, _)| asked), Some(usage), "the earlier in the order keeps it");
        let other = Holder { target: HotkeyTarget::Quiet, name: None };
        assert_eq!(state_of(&back, &target), Some(LineState::ClashLost { other, chord: chord(letter) }));
    }
}

#[test]
fn the_first_start_with_a_module_back_names_the_one_that_lost_its_chord() {
    for (module, _, _, _, letter) in TOOLS {
        let before = ModuleSet::ALL.without(module);
        let back = given_to_the_hive(ModuleSet::ALL, letter);
        assert_eq!(taken(&back, before), [Taken { module, chord: chord(letter), loser: work() }]);
        assert_eq!(taken(&back, ModuleSet::ALL), [], "{module:?}: said, and there since");
        assert_eq!(taken(&given_to_the_hive(before, letter), before), [], "{module:?}: still not added");
        assert_eq!(taken(&sources(ModuleSet::ALL), before), [], "{module:?}: no one had its chord");
        let quiet = ShortcutSources { quiet: HotkeySetting::Chord(chord(letter)), ..given_to_the_hive(ModuleSet::ALL, letter) };
        assert_eq!(taken(&quiet, before), [], "{module:?}: an earlier one keeps it, and nothing was taken");
    }
}

#[test]
fn the_history_s_chord_comes_back_with_the_first_module_that_keeps_one() {
    let given = |modules| given_to_the_hive(modules, b'H');
    let one = ModuleSet::NONE.with(Module::Hexsnap);
    assert_eq!(taken(&given(one), ModuleSet::NONE), [Taken { module: Module::Hexsnap, chord: chord(b'H'), loser: work() }]);
    assert_eq!(taken(&given(ModuleSet::ALL), one), [], "it was there already");
}

#[test]
fn print_screen_is_neither_asked_for_nor_watched_without_hexsnap() {
    let without = ModuleSet::ALL.without(Module::Hexsnap);
    for print_screen_owner in [PrintScreenOwner::Free, PrintScreenOwner::Windows] {
        let on = |modules| ShortcutSources { print_screen: true, print_screen_owner, ..sources(modules) };
        let entry = print_screen_entry(&on(without));
        assert_eq!(entry, SwitchEntry { live: false, inactive: None }, "nothing is said to hold it back either");
        assert!(!entry.is_watched());
        let back = print_screen_entry(&on(ModuleSet::ALL));
        assert!(back.is_watched(), "{print_screen_owner:?}");
        assert_eq!(back.live, print_screen_owner == PrintScreenOwner::Free);
    }
    let off = ShortcutSources { print_screen: false, ..sources(ModuleSet::ALL) };
    assert!(!print_screen_entry(&off).is_watched(), "nor while its switch is off");
}

/// The key's sync reads the switch as its file has it and writes nothing, and
/// the watch follows the entry, not the switch.
#[test]
fn the_print_screen_key_follows_its_entry_and_leaves_its_setting_alone() {
    let source = include_str!("../print_screen_key.rs");
    let start = source.find("fn sync_print_screen_once(").expect("defined");
    let body = &source[start..start + source[start..].find("\n    }\n").expect("closed")];
    let entry = body.find("let entry = print_screen_entry(&self.shortcut_sources());").expect("the entry");
    let watch = body.find("self.follow_print_screen_watch(entry.is_watched());").expect("the watch");
    let sync = body.find("sync_switch(&mut LiveHotkeys(self), entry);").expect("the key");
    assert!(entry < watch && watch < sync);
    assert_eq!(source.matches("PrintScreenWatch::spawn(").count(), 1, "one way to watch");
    assert_eq!(source.matches("self.follow_print_screen_watch(").count(), 1, "asked once");
    assert!(!source.contains("commit_"), "no setting is written");
}

#[test]
fn a_module_not_added_keeps_one_line_on_the_keyboard_page_which_says_so() {
    let every = lines(&sources(ModuleSet::ALL));
    let videos = SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Video)).count();
    for (module, _, _, group, _) in TOOLS {
        let shown = lines(&sources(ModuleSet::ALL.without(module)));
        let left: Vec<&ShortcutLine> = shown.iter().filter(|line| line.group == group).collect();
        assert_eq!(left.len(), 1, "{module:?}: the shortcut that opens it");
        assert!(left[0].target().is_some() && left[0].hotkey().is_some());
        assert_eq!(left[0].state, LineState::NotAdded(module));
        assert!(every.iter().all(|line| !matches!(line.state, LineState::NotAdded(_))));
        let own = every.iter().filter(|line| line.group == group).count() - 1;
        let editor = if module == Module::Hexsnap { videos } else { 0 };
        assert_eq!(every.len() - shown.len(), own + editor, "{module:?}: its own lines and no other");
    }
    let bare = lines(&sources(ModuleSet::NONE));
    let video = |line: &ShortcutLine| matches!(line.source, LineSource::Table(id) if id.starts_with("video."));
    assert!(bare.iter().all(|line| !video(line) && line.target() != Some(&HotkeyTarget::History)));
}

#[test]
fn the_shortcuts_taken_are_said_once_the_writer_that_keeps_it_runs() {
    let workers = include_str!("../metrics.rs");
    let start = workers.find("pub fn spawn_workers(").expect("defined");
    let body = &workers[start..start + workers[start..].find("\n    }\n").expect("closed")];
    let writer = body.find("self.spawn_settings_workers()?;").expect("the writer");
    assert!(writer < body.find("self.say_shortcuts_taken();").expect("said"));
    assert!(!include_str!("../startup.rs").contains("say_shortcuts_taken"), "no writer runs yet there");
}
