//! The lines the Keyboard page reads from the registry: a chord asked for
//! twice goes to the earlier shortcut and the later says it does not work,
//! a refusal and what a gate holds back become the state they are, a fixed
//! key behind a chord a shortcut holds is shadowed, each line sits in its
//! owner's group, and the keys the Settings window is listed with reach it
//! as the keys the list's own test feeds it.

// -- Crate Imports --
use super::entries::{RoutineSource, ShortcutSources};
use super::shortcut_rows::{WinTaken, shortcut_lines};
use super::status::{Refusal, RefusalBook};
use crate::app::input_words::start_key_event;
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting, ModuleSet};
use crate::platform::{Key, KeyEvent, KeyModifiers, PrintScreenOwner};
use crate::shortcuts::{POINTER_KEYS, SURFACE_KEYS, Scope, Surface, TOOL_KEYS, ToolScope};
use crate::ui::{
    Holder, HotkeyTarget, LineSource, LineState, ListGroup, ShortcutLine, StartKey, StartKeyEvent, StartModifiers, WinKey,
};

const fn ctrl_alt(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(letter) }
}

const fn set(chord: HotkeyChord) -> HotkeySetting {
    HotkeySetting::Chord(chord)
}

fn sources() -> ShortcutSources<'static> {
    ShortcutSources {
        modules: ModuleSet::ALL,
        start: HotkeySetting::Off,
        put_back: HotkeySetting::Off,
        quiet: HotkeySetting::Off,
        tray: HotkeySetting::Off,
        tray_held: true,
        history: HotkeySetting::Off,
        ring: HotkeySetting::Off,
        dock_step: HotkeySetting::Off,
        docked: true,
        measure_registered: None,
        pick_registered: None,
        measure_stored: HotkeySetting::Off,
        pick_stored: HotkeySetting::Off,
        snap: None,
        clipboard: HotkeySetting::Off,
        print_screen: false,
        print_screen_owner: PrintScreenOwner::Free,
        hives: Vec::new(),
        routines: Vec::new(),
    }
}

fn name_of(target: &HotkeyTarget) -> String {
    match target {
        HotkeyTarget::Hive(id) | HotkeyTarget::Routine(id) => id.to_uppercase(),
        _ => String::new(),
    }
}

const WIN_HELD: WinTaken = WinTaken { tap: true, chords: true, clipboard: true };

fn lines(sources: &ShortcutSources, refusals: &RefusalBook, quiet: bool) -> Vec<ShortcutLine> {
    shortcut_lines(sources, refusals, (quiet, WIN_HELD), &name_of)
}

#[test]
fn the_windows_key_chords_the_hook_takes_are_listed_under_hexway_and_wait_when_left_to_windows() {
    let win = |all: &[ShortcutLine]| -> Vec<(WinKey, LineState)> {
        all.iter()
            .filter_map(|line| match line.source {
                LineSource::Win(key) => Some((key, line.state.clone())),
                _ => None,
            })
            .collect()
    };
    let held = win(&lines(&sources(), &RefusalBook::default(), false));
    let keys = [WinKey::Tap, WinKey::Number, WinKey::Tray, WinKey::Taskbar, WinKey::QuickLink, WinKey::ClipboardHistory];
    assert_eq!(held.iter().map(|(key, _)| *key).collect::<Vec<_>>(), keys, "one line for each chord the hook names");
    assert!(held.iter().all(|(_, state)| *state == LineState::Working));
    let tap_only = WinTaken { tap: true, chords: false, clipboard: false };
    let partly = win(&shortcut_lines(&sources(), &RefusalBook::default(), (false, tap_only), &name_of));
    assert_eq!(partly[0].1, LineState::Working, "the key alone follows its own switch");
    assert!(partly[1..].iter().all(|(_, state)| *state == LineState::WaitsForWindows));
    let all = lines(&sources(), &RefusalBook::default(), false);
    let groups = |group| all.iter().filter(|line| line.group == group && matches!(line.source, LineSource::Win(_))).count();
    assert_eq!((groups(ListGroup::Hexway), groups(ListGroup::Hexboard)), (5, 1));
}

#[test]
fn win_v_follows_its_own_switch_and_has_no_line_without_hexboard() {
    let line = |sources: &ShortcutSources, clipboard| {
        let taken = WinTaken { clipboard, ..WIN_HELD };
        let all = shortcut_lines(sources, &RefusalBook::default(), (false, taken), &name_of);
        all.into_iter().find(|line| line.source == LineSource::Win(WinKey::ClipboardHistory)).map(|line| line.state)
    };
    assert_eq!(line(&sources(), true), Some(LineState::Working));
    assert_eq!(line(&sources(), false), Some(LineState::WaitsForWindows), "the other chords taken all the same");
    let mut without = sources();
    without.modules = without.modules.without(crate::config::Module::Hexboard);
    assert_eq!(line(&without, false), None);
}

fn of(lines: &[ShortcutLine], target: &HotkeyTarget) -> ShortcutLine {
    lines.iter().find(|line| line.target() == Some(target)).cloned().expect("the target has a line")
}

fn table<'a>(lines: &'a [ShortcutLine], id: &str, group: ListGroup) -> &'a ShortcutLine {
    lines
        .iter()
        .find(|line| line.group == group && matches!(line.source, LineSource::Table(key) if key == id))
        .expect("the key has a line in the group")
}

fn holder(target: HotkeyTarget, name: Option<&str>) -> Holder {
    Holder { target, name: name.map(str::to_owned) }
}

#[test]
fn a_chord_asked_for_twice_goes_to_the_earlier_and_the_later_says_it_does_not_work() {
    let mut taken = sources();
    taken.quiet = set(ctrl_alt(b'A'));
    taken.hives = vec![("work", set(ctrl_alt(b'A')))];
    let all = lines(&taken, &RefusalBook::default(), false);
    let work = HotkeyTarget::Hive("work".to_owned());
    assert_eq!(of(&all, &HotkeyTarget::Quiet).state, LineState::ClashKept(holder(work, Some("WORK"))));
    let lost = LineState::ClashLost { other: holder(HotkeyTarget::Quiet, None), chord: ctrl_alt(b'A') };
    assert_eq!(of(&all, &HotkeyTarget::Hive("work".to_owned())).state, lost);
    assert_eq!(of(&all, &HotkeyTarget::PutBack).state, LineState::Working, "unbound says nothing");
}

#[test]
fn a_refusal_is_the_state_it_is_and_reads_pending_while_the_startup_tries_run() {
    let mut asked = sources();
    asked.hives = vec![("work", set(ctrl_alt(b'B'))), ("mail", set(ctrl_alt(b'C'))), ("news", set(ctrl_alt(b'D')))];
    let mut book = RefusalBook::default();
    let usage = |id: &str| HotkeyHolder::Numbered(HotkeyUse::Hive(id.to_owned()));
    book.refuse(usage("work"), ctrl_alt(b'B'), Refusal::TakenByAnotherApp);
    book.refuse(usage("mail"), ctrl_alt(b'C'), Refusal::Os("error 1409".to_owned()));
    book.refuse(usage("news"), ctrl_alt(b'D'), Refusal::HeldBy(HotkeyHolder::Start));
    let all = lines(&asked, &book, false);
    let state = |id: &str| of(&all, &HotkeyTarget::Hive(id.to_owned())).state;
    assert_eq!(state("work"), LineState::TakenByApp(ctrl_alt(b'B')));
    assert_eq!(state("mail"), LineState::Refused { chord: ctrl_alt(b'C'), reason: "error 1409".to_owned() });
    assert_eq!(state("news"), LineState::ClashLost { other: holder(HotkeyTarget::Start, None), chord: ctrl_alt(b'D') });
    let waiting = lines(&asked, &book, true);
    assert_eq!(of(&waiting, &HotkeyTarget::Hive("work".to_owned())).state, LineState::Pending(ctrl_alt(b'B')));
}

#[test]
fn what_a_gate_holds_back_is_waiting_and_a_chord_not_set_says_nothing() {
    let mut gated = sources();
    gated.tray = set(ctrl_alt(b'T'));
    gated.tray_held = false;
    gated.routines = vec![
        RoutineSource { id: "ready", hotkey: set(ctrl_alt(b'R')), usable: true },
        RoutineSource { id: "broken", hotkey: set(ctrl_alt(b'X')), usable: false },
        RoutineSource { id: "idle", hotkey: HotkeySetting::Off, usable: false },
    ];
    let all = lines(&gated, &RefusalBook::default(), false);
    assert_eq!(of(&all, &HotkeyTarget::Tray).state, LineState::WaitsForTray(ctrl_alt(b'T')));
    let routine = |id: &str| of(&all, &HotkeyTarget::Routine(id.to_owned())).state;
    assert_eq!(routine("ready"), LineState::Working);
    assert_eq!(routine("broken"), LineState::WaitsToRun(ctrl_alt(b'X')));
    assert_eq!(routine("idle"), LineState::Working, "nothing is reserved without a chord");
    gated.tray_held = true;
    let held = lines(&gated, &RefusalBook::default(), false);
    assert_eq!(of(&held, &HotkeyTarget::Tray).state, LineState::Working);
}

#[test]
fn a_fixed_key_behind_a_chord_a_shortcut_holds_is_shadowed() {
    let ctrl = |letter| HotkeyChord { control: true, alt: false, shift: false, key: HotkeyKey::Letter(letter) };
    let mut shadowing = sources();
    shadowing.put_back = set(ctrl(b'Z'));
    shadowing.measure_registered = Some(ctrl(b'C'));
    shadowing.measure_stored = set(ctrl(b'C'));
    let all = lines(&shadowing, &RefusalBook::default(), false);
    let undo = LineState::Shadowed { by: holder(HotkeyTarget::PutBack, None), chord: ctrl(b'Z') };
    assert_eq!(table(&all, "settings.undo", ListGroup::Windows).state, undo);
    let copy = LineState::Shadowed { by: holder(HotkeyTarget::Measure, None), chord: ctrl(b'C') };
    assert_eq!(table(&all, "span.copy", ListGroup::Hexspan).state, copy);
    assert_eq!(table(&all, "settings.redo", ListGroup::Windows).state, LineState::Working);
    let unheld = lines(&sources(), &RefusalBook::default(), false);
    assert_eq!(table(&unheld, "span.copy", ListGroup::Hexspan).state, LineState::Working, "no chord, no shadow");
}

#[test]
fn the_converters_swap_key_is_shadowed_by_a_global_chord_on_it_and_by_nothing_else() {
    let chord = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(b'S') };
    let mut shadowing = sources();
    shadowing.quiet = set(chord);
    let all = lines(&shadowing, &RefusalBook::default(), false);
    let shadowed = LineState::Shadowed { by: holder(HotkeyTarget::Quiet, None), chord };
    assert_eq!(table(&all, "converter.swap", ListGroup::Converter).state, shadowed);
    assert_eq!(table(&all, "converter.copy", ListGroup::Converter).state, LineState::Working);
    let unheld = lines(&sources(), &RefusalBook::default(), false);
    assert_eq!(table(&unheld, "converter.swap", ListGroup::Converter).state, LineState::Working);
}

#[test]
fn every_shortcut_is_listed_once_in_the_group_of_its_owner() {
    let mut full = sources();
    full.hives = vec![("work", HotkeySetting::Off)];
    full.routines = vec![RoutineSource { id: "ready", hotkey: HotkeySetting::Off, usable: true }];
    let all = lines(&full, &RefusalBook::default(), false);
    let group = |target: HotkeyTarget| of(&all, &target).group;
    assert_eq!(group(HotkeyTarget::Start), ListGroup::Start);
    assert_eq!(group(HotkeyTarget::Quiet), ListGroup::Hexway);
    assert_eq!(group(HotkeyTarget::Tray), ListGroup::Hexway);
    assert_eq!(group(HotkeyTarget::History), ListGroup::Hexway);
    assert_eq!(group(HotkeyTarget::QuickRing), ListGroup::Hexway);
    assert_eq!(group(HotkeyTarget::PutBack), ListGroup::Hives);
    assert_eq!(group(HotkeyTarget::Hive("work".to_owned())), ListGroup::Hives);
    assert_eq!(group(HotkeyTarget::Routine("ready".to_owned())), ListGroup::Routines);
    assert_eq!(group(HotkeyTarget::Measure), ListGroup::Hexspan);
    assert_eq!(group(HotkeyTarget::Pick), ListGroup::Hexpick);
    assert_eq!(group(HotkeyTarget::Snap), ListGroup::Hexsnap);
    assert_eq!(group(HotkeyTarget::Clipboard), ListGroup::Hexboard);
    assert_eq!(of(&all, &HotkeyTarget::Hive("work".to_owned())).source.clone(), LineSource::Hotkey {
        target: HotkeyTarget::Hive("work".to_owned()),
        name: Some("WORK".to_owned()),
        hotkey: HotkeySetting::Off,
    });
    let hotkeys = all.iter().filter(|line| line.target().is_some()).count();
    assert_eq!(hotkeys, 13, "eleven globals, a hive and a routine; Print Screen's switch is no chord");
    let win = all.iter().filter(|line| matches!(line.source, LineSource::Win(_))).count();
    let fixed = all.len() - hotkeys - win;
    let tool = |scope: ToolScope| TOOL_KEYS.iter().filter(|def| def.scope == Scope::Tool(scope)).count();
    let both = tool(ToolScope::Both);
    let gestures: usize = POINTER_KEYS.iter().map(|key| if key.scope == ToolScope::Both { 2 } else { 1 }).sum();
    let per_tool = tool(ToolScope::Span) + tool(ToolScope::Pick) + tool(ToolScope::Snap);
    assert_eq!(fixed, per_tool + both * 2 + gestures + SURFACE_KEYS.len());
    for def in TOOL_KEYS.iter().filter(|def| def.scope == Scope::Tool(ToolScope::Snap)) {
        table(&all, def.id, ListGroup::Hexsnap);
    }
    for def in TOOL_KEYS.iter().filter(|def| def.scope == Scope::Tool(ToolScope::Both)) {
        table(&all, def.id, ListGroup::Hexspan);
        table(&all, def.id, ListGroup::Hexpick);
    }
    let converter = all.iter().filter(|line| line.group == ListGroup::Converter).count();
    assert_eq!(converter, 5, "the converter's group lists close, copy, swap, category and search");
    for def in &SURFACE_KEYS {
        let wanted = match def.scope {
            Scope::Surface(Surface::Start) => ListGroup::Start,
            Scope::Surface(Surface::Converter) => ListGroup::Converter,
            _ => ListGroup::Windows,
        };
        table(&all, def.id, wanted);
    }
}

#[test]
fn the_keys_the_settings_window_is_listed_with_reach_it_as_the_list_s_own_test_feeds_them() {
    let press = |key, control, alt| KeyEvent::Pressed {
        key,
        modifiers: KeyModifiers { shift: false, control, alt },
        repeat: false,
    };
    let reaches = |event: KeyEvent, key, control, alt| {
        let modifiers = StartModifiers { shift: false, control, alt };
        assert_eq!(start_key_event(event), Some(StartKeyEvent::Pressed { key, modifiers, repeat: false }));
    };
    reaches(press(Key::Letter('F'), true, false), StartKey::Find, true, false);
    reaches(press(Key::Letter('Z'), true, false), StartKey::Undo, true, false);
    reaches(press(Key::Letter('Y'), true, false), StartKey::Redo, true, false);
    reaches(press(Key::ArrowLeft, false, true), StartKey::Left, false, true);
    reaches(press(Key::ArrowRight, false, true), StartKey::Right, false, true);
}
