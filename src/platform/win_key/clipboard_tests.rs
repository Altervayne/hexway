//! Win+V through the hook's rules: taken alone and only while it is
//! Hexboard's, given back when that ends mid-chord, and nothing of a held V
//! left for the panel it opens.

// -- Crate Imports --
use super::chords::{VK_T, VK_V, WinChord, WinChordMods};
use super::key_config::WinKeyConfig;
use super::rules::{HookDirective, HookGate, HookKey, HookRules, InjectedKey, VK_LWIN, VK_RWIN};

const OPEN: HookGate = HookGate { take: true };
const GIVEN_BACK: HookDirective = HookDirective::FlushInject(InjectedKey { vk: VK_V });

fn config(clipboard: bool) -> WinKeyConfig {
    WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard, repeat_wait: 1_200, exclusions: Vec::new() }
}

fn key(vk: u32, down: bool, time: u32) -> HookKey {
    HookKey { vk, down, ours: false, win_held: true, already_down: false, modifiers_down: WinChordMods::default(), time }
}

fn taken(chord: WinChord) -> HookDirective {
    HookDirective::TakeChord(vec![chord])
}

/// Rules that took Win and `vk` down, under `config`.
fn chord_down(vk: u32, config: &WinKeyConfig) -> HookRules {
    let mut rules = HookRules::default();
    assert_eq!(rules.on_key(key(VK_LWIN, true, 0), config, OPEN), HookDirective::Pass);
    assert_eq!(rules.on_key(key(vk, true, 10), config, OPEN), HookDirective::Swallow);
    rules
}

#[test]
fn win_v_alone_opens_hexboard_on_the_windows_key_s_release() {
    let mut rules = chord_down(VK_V, &config(true));
    assert_eq!(rules.on_key(key(VK_V, true, 40), &config(true), OPEN), HookDirective::Swallow, "its repeat");
    assert_eq!(rules.on_key(key(VK_V, false, 50), &config(true), OPEN), HookDirective::Swallow);
    assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(true), OPEN), taken(WinChord::ClipboardHistory));
    assert!(!rules.holds_over(), "V came up first");
}

#[test]
fn with_shift_ctrl_or_alt_win_v_stays_windows() {
    for modifier in [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5] {
        let mut rules = HookRules::default();
        rules.on_key(key(VK_LWIN, true, 0), &config(true), OPEN);
        rules.on_key(key(modifier, true, 5), &config(true), OPEN);
        for event in [key(VK_V, true, 10), key(VK_V, false, 20), key(VK_LWIN, false, 30)] {
            assert_eq!(rules.on_key(event, &config(true), OPEN), HookDirective::Pass, "{modifier:#x} pressed after Win");
        }
    }
    for held in [
        WinChordMods { shift: true, ..WinChordMods::default() },
        WinChordMods { control: true, ..WinChordMods::default() },
        WinChordMods { alt: true, ..WinChordMods::default() },
    ] {
        let mut rules = HookRules::default();
        rules.on_key(HookKey { modifiers_down: held, ..key(VK_LWIN, true, 0) }, &config(true), OPEN);
        assert_eq!(rules.on_key(key(VK_V, true, 10), &config(true), OPEN), HookDirective::Pass, "{held:?} from before Win");
    }
}

#[test]
fn while_it_is_not_hexboard_s_windows_gets_the_whole_chord() {
    let off = config(false);
    let no_shortcuts = WinKeyConfig { shortcuts: false, ..config(true) };
    for config in [off, no_shortcuts] {
        let mut rules = HookRules::default();
        for event in [key(VK_LWIN, true, 0), key(VK_V, true, 10), key(VK_V, false, 20), key(VK_LWIN, false, 30)] {
            assert_eq!(rules.on_key(event, &config, OPEN), HookDirective::Pass, "{config:?}");
        }
    }
    // An app that keeps the Windows key is in front.
    let mut rules = HookRules::default();
    for event in [key(VK_LWIN, true, 0), key(VK_V, true, 10), key(VK_LWIN, false, 30)] {
        assert_eq!(rules.on_key(event, &config(true), HookGate { take: false }), HookDirective::Pass);
    }
}

#[test]
fn given_back_between_the_press_and_the_release_v_goes_to_windows() {
    let mut rules = chord_down(VK_V, &config(true));
    assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(false), OPEN), GIVEN_BACK);
    assert!(rules.swallows_held_over(VK_V, true, false, 600), "still down, it types nothing");
    assert!(rules.swallows_held_over(VK_V, false, false, 650));
    assert!(!rules.swallows_held_over(VK_V, true, false, 700), "the next press is typed");
    // Let go before Win, it leaves nothing to follow.
    let mut rules = chord_down(VK_V, &config(true));
    rules.on_key(key(VK_V, false, 50), &config(true), OPEN);
    assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(false), OPEN), GIVEN_BACK);
    assert!(!rules.holds_over());
    // The same when an app that keeps the Windows key came in front, and when
    // Windows never registered the Windows key's press.
    for (win_held, take) in [(true, false), (false, true)] {
        let mut rules = chord_down(VK_V, &config(true));
        assert_eq!(rules.on_key(HookKey { win_held, ..key(VK_LWIN, false, 60) }, &config(true), HookGate { take }), GIVEN_BACK);
        assert!(rules.swallows_held_over(VK_V, true, false, 600));
    }
    // The other chords do not follow Hexboard's switch.
    let mut rules = chord_down(VK_T, &config(true));
    assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(false), OPEN), taken(WinChord::Taskbar));
}

#[test]
fn a_v_followed_by_another_key_is_put_back_before_it() {
    let mut rules = chord_down(VK_V, &config(true));
    assert_eq!(rules.on_key(key(0x45, true, 20), &config(true), OPEN), GIVEN_BACK);
    assert_eq!(rules.on_key(key(VK_LWIN, false, 30), &config(true), OPEN), HookDirective::Pass);
    assert!(!rules.holds_over());
}

#[test]
fn a_chord_s_key_still_down_after_win_types_nothing_into_what_it_opened() {
    for (vk, chord) in [(VK_V, WinChord::ClipboardHistory), (VK_T, WinChord::Taskbar)] {
        let mut rules = chord_down(vk, &config(true));
        assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(true), OPEN), taken(chord));
        assert!(rules.holds_over());
        assert!((1..100).all(|repeat| rules.swallows_held_over(vk, true, false, 60 + repeat * 33)));
        assert!(rules.swallows_held_over(vk, false, false, 3400));
        assert!(!rules.swallows_held_over(vk, true, false, 3500), "the next press is typed");
    }
}

#[test]
fn with_both_win_keys_down_win_v_releases_the_one_that_came_up() {
    let mut rules = HookRules::default();
    rules.on_key(key(VK_LWIN, true, 0), &config(true), OPEN);
    rules.on_key(key(VK_RWIN, true, 5), &config(true), OPEN);
    rules.on_key(key(VK_V, true, 10), &config(true), OPEN);
    assert_eq!(rules.on_key(key(VK_LWIN, false, 60), &config(true), OPEN), taken(WinChord::ClipboardHistory));
    assert_eq!(rules.win_vk(), VK_LWIN);
    assert!(rules.swallows_held_over(VK_V, true, false, 600));
    assert_eq!(rules.on_key(key(VK_RWIN, false, 700), &config(true), OPEN), HookDirective::Pass);
}

#[test]
fn a_new_press_of_win_ends_what_the_last_chord_held() {
    let mut rules = chord_down(VK_V, &config(true));
    rules.on_key(key(VK_LWIN, false, 60), &config(true), OPEN);
    rules.on_key(key(VK_LWIN, true, 90), &config(true), HookGate { take: false });
    assert!(!rules.holds_over(), "even one the hook leaves to Windows");
}
