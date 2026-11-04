//! The Windows key hook's two small decisions, kept pure so they are tested
//! without Windows: whether the gate lets the hook take anything, and whether
//! the Windows key counts as held at a key event.

/// The gate before the excluded-app check: a switch is on and no app in
/// exclusive fullscreen is in front.
pub(super) fn gate_allows(takes_anything: bool, exclusive_front: bool) -> bool {
    takes_anything && !exclusive_front
}

/// Whether the Windows key counts as held at this event. `read` is Windows'
/// own key state and runs only when it matters: a tracked Win release or a
/// tracked other key. Hexway's own keys, a Win press and an untracked Win
/// release need no read.
pub(super) fn win_held_from(ours: bool, is_win: bool, tracked: bool, down: bool, read: impl FnOnce() -> bool) -> bool {
    ours || (is_win && (!tracked || down)) || read()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{gate_allows, win_held_from};

    #[test]
    fn the_gate_closes_for_exclusive_fullscreen_and_for_no_switch_only() {
        assert!(gate_allows(true, false), "borderless fullscreen is no reason to stand aside");
        assert!(!gate_allows(true, true), "exclusive fullscreen in front");
        assert!(!gate_allows(false, false), "both switches off");
        assert!(!gate_allows(false, true));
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
}
