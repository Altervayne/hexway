//! The Windows key hook's two small decisions, kept pure so they are tested
//! without Windows: whether the gate lets the hook take anything, whether the
//! Windows key counts as held at a key event, and whether a pressed key was
//! already down.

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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::rules::{HookDirective, HookGate, HookKey, HookRules, VK_LWIN, WinChord, WinKeyConfig};
    use super::{already_down_from, gate_allows, win_held_from};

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
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, exclusions: Vec::new() };
        let gate = HookGate { take: gate_allows(config.takes_anything(), false, || unreachable!("nothing is excluded")) };
        let key = |down, win_held| HookKey { vk: VK_LWIN, down, ours: false, win_held, already_down: false };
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
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, exclusions: Vec::new() };
        let gate = HookGate { take: true };
        let mut rules = HookRules::default();
        let win = HookKey { vk: VK_LWIN, down: true, ours: false, win_held: true, already_down: false };
        rules.on_key(win, &config, gate);
        // Windows still holds the B pressed before Win: its repeat and release pass.
        let already_down = already_down_from(false, false, rules.win_down(), true, || true);
        let b = HookKey { vk: 0x42, down: true, ours: false, win_held: true, already_down };
        assert_eq!(rules.on_key(b, &config, gate), HookDirective::Pass);
        assert_eq!(rules.on_key(HookKey { down: false, already_down: false, ..b }, &config, gate), HookDirective::Pass);
    }
}
