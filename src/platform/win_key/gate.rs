//! The Windows key hook's small decisions, kept pure so they are tested
//! without Windows: whether the gate lets the hook take anything, whether the
//! Windows key counts as held at a key event, whether a pressed key was
//! already down, and which modifiers were already down when a hold starts.

// -- Crate Imports --
use super::rules::{VK_CONTROL, VK_MENU, VK_SHIFT, WinChordMods};

/// Whether the hook takes anything now: a switch is on and the app in front
/// is not excluded. `excluded` asks which app is in front, so it runs only
/// when a switch is on and the exclusion list names an app. No fullscreen
/// state closes the gate: over an app in exclusive fullscreen the key opens
/// Hexway's Start as it does anywhere else.
pub(super) fn gate_allows(takes_anything: bool, exclusions_listed: bool, excluded: impl FnOnce() -> bool) -> bool {
    takes_anything && (!exclusions_listed || !excluded())
}

/// Whether the Windows key counts as held at this event. `read` is Windows'
/// own key state and runs only when it matters: a tracked Win release or a
/// tracked other key. Hexway's own keys, a Win press and an untracked Win
/// release need no read.
pub(super) fn win_held_from(ours: bool, is_win: bool, tracked: bool, down: bool, read: impl FnOnce() -> bool) -> bool {
    ours || (is_win && (!tracked || down)) || read()
}

/// Whether Windows already had a pressed key down: the repeat of a key held
/// from before the hold. `read` is Windows' own state of that key, before
/// this event, and runs only for a press of a key other than Win while a hold
/// is tracked.
pub(super) fn already_down_from(ours: bool, is_win: bool, tracked: bool, down: bool, read: impl FnOnce() -> bool) -> bool {
    !ours && !is_win && tracked && down && read()
}

/// Which of Shift, Ctrl and Alt Windows already had down at a Win press that
/// starts a hold: the hook never saw their presses. `read` is Windows' own
/// state of one key, before this event, and runs once per modifier, only for
/// a Win press while no hold is tracked.
pub(super) fn modifiers_down_from(
    ours: bool,
    is_win: bool,
    tracked: bool,
    down: bool,
    mut read: impl FnMut(u32) -> bool,
) -> WinChordMods {
    if ours || !is_win || tracked || !down {
        return WinChordMods::default();
    }
    WinChordMods { shift: read(VK_SHIFT), control: read(VK_CONTROL), alt: read(VK_MENU) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::rules::{
        HookDirective, HookGate, HookKey, HookRules, VK_LWIN, WinChord, WinChordMods, WinKeyConfig,
    };
    use super::super::rules::{VK_CONTROL, VK_MENU, VK_SHIFT};
    use super::{already_down_from, gate_allows, modifiers_down_from, win_held_from};

    #[test]
    fn the_gate_closes_for_no_switch_or_an_excluded_app_only_and_asks_for_the_app_only_when_listed() {
        let gate = |takes_anything, listed, front_excluded: bool| {
            let mut asked = false;
            let open = gate_allows(takes_anything, listed, || {
                asked = true;
                front_excluded
            });
            (open, asked)
        };
        assert_eq!(gate(true, false, false), (true, false), "any app in front, fullscreen or not");
        assert_eq!(gate(true, true, false), (true, true), "the app in front is not excluded");
        assert_eq!(gate(true, true, true), (false, true), "an excluded app in front");
        assert_eq!(gate(false, true, true), (false, false), "both switches off");
        assert_eq!(gate(false, false, false), (false, false));
    }

    #[test]
    fn with_the_gate_open_a_win_press_windows_never_registered_is_still_not_taken() {
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        let gate = HookGate { take: gate_allows(config.takes_anything(), false, || unreachable!("nothing is excluded")) };
        let key = |down, win_held| HookKey {
            vk: VK_LWIN, down, ours: false, win_held, already_down: false, modifiers_down: WinChordMods::default(), time: 0,
        };
        let mut rules = HookRules::default();
        assert_eq!(rules.on_key(key(true, true), &config, gate), HookDirective::Pass);
        // A game's own hook swallowed the press: Windows reports the key up.
        let held = win_held_from(false, true, rules.win_down(), false, || false);
        assert_eq!(rules.on_key(key(false, held), &config, gate), HookDirective::Pass, "no Start");
        let mut rules = HookRules::default();
        rules.on_key(key(true, true), &config, gate);
        let held = win_held_from(false, true, rules.win_down(), false, || true);
        assert_eq!(rules.on_key(key(false, held), &config, gate), HookDirective::TakeChord(vec![WinChord::Start]));
    }

    #[test]
    fn windows_key_state_is_read_only_for_a_tracked_release_or_a_tracked_other_key() {
        let read = |ours, is_win, tracked, down, state: bool| {
            let mut reads = 0;
            let held = win_held_from(ours, is_win, tracked, down, || {
                reads += 1;
                state
            });
            (held, reads == 1)
        };
        assert_eq!(read(false, true, false, true, false), (true, false), "untracked Win press");
        assert_eq!(read(false, true, false, false, false), (true, false), "untracked Win release");
        assert_eq!(read(false, true, true, true, false), (true, false), "tracked Win repeat");
        assert_eq!(read(false, true, true, false, false), (false, true), "tracked Win release, swallowed");
        assert_eq!(read(false, true, true, false, true), (true, true), "tracked Win release, registered");
        assert_eq!(read(false, false, true, true, false), (false, true), "tracked other key");
        assert_eq!(read(true, false, true, true, false), (true, false), "Hexway's own key");
    }

    #[test]
    fn a_key_is_read_as_already_down_only_for_a_tracked_press_of_another_key() {
        let read = |ours, is_win, tracked, down, state: bool| {
            let mut reads = 0;
            let already = already_down_from(ours, is_win, tracked, down, || {
                reads += 1;
                state
            });
            (already, reads == 1)
        };
        assert_eq!(read(false, false, true, true, true), (true, true), "a repeat of a key held from before");
        assert_eq!(read(false, false, true, true, false), (false, true), "a fresh press");
        assert_eq!(read(false, false, false, true, true), (false, false), "no hold tracked");
        assert_eq!(read(false, false, true, false, true), (false, false), "a release");
        assert_eq!(read(false, true, true, true, true), (false, false), "the Windows key");
        assert_eq!(read(true, false, true, true, true), (false, false), "Hexway's own key");
    }

    #[test]
    fn a_key_held_from_before_win_reaches_the_system_both_ways() {
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        let gate = HookGate { take: true };
        let mut rules = HookRules::default();
        let win = HookKey {
            vk: VK_LWIN,
            down: true,
            ours: false,
            win_held: true,
            already_down: false,
            modifiers_down: WinChordMods::default(),
            time: 0,
        };
        rules.on_key(win, &config, gate);
        // Windows still holds the B pressed before Win: its repeat and release pass.
        let already_down = already_down_from(false, false, rules.win_down(), true, || true);
        let b = HookKey { vk: 0x42, already_down, ..win };
        assert_eq!(rules.on_key(b, &config, gate), HookDirective::Pass);
        assert_eq!(rules.on_key(HookKey { down: false, already_down: false, ..b }, &config, gate), HookDirective::Pass);
    }

    #[test]
    fn modifiers_are_read_once_each_and_only_for_a_win_press_that_starts_a_hold() {
        let read = |ours, is_win, tracked, down| {
            let mut asked = Vec::new();
            let held = modifiers_down_from(ours, is_win, tracked, down, |vk| {
                asked.push(vk);
                vk != VK_MENU
            });
            (held, asked)
        };
        assert_eq!(
            read(false, true, false, true),
            (WinChordMods { shift: true, control: true, alt: false }, vec![VK_SHIFT, VK_CONTROL, VK_MENU]),
            "a Win press that starts a hold"
        );
        let none = (WinChordMods::default(), Vec::new());
        assert_eq!(read(false, true, true, true), none, "a Win repeat keeps the hold's own");
        assert_eq!(read(false, true, false, false), none, "a Win release");
        assert_eq!(read(false, false, false, true), none, "another key");
        assert_eq!(read(true, true, false, true), none, "Hexway's own key");
    }

    #[test]
    fn shift_held_from_before_win_reaches_a_taken_number() {
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        let gate = HookGate { take: true };
        let mut rules = HookRules::default();
        let modifiers_down = modifiers_down_from(false, true, rules.win_down(), true, |vk| vk == VK_SHIFT);
        let win = HookKey { vk: VK_LWIN, down: true, ours: false, win_held: true, already_down: false, modifiers_down, time: 0 };
        rules.on_key(win, &config, gate);
        let three = HookKey { vk: 0x33, modifiers_down: WinChordMods::default(), ..win };
        assert_eq!(rules.on_key(three, &config, gate), HookDirective::Swallow);
        assert_eq!(
            rules.on_key(HookKey { down: false, ..win }, &config, gate),
            HookDirective::TakeChord(vec![WinChord::Number(3, WinChordMods { shift: true, ..WinChordMods::default() })])
        );
    }
}
