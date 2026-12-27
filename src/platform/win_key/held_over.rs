//! A chord key still down once the Windows key came up, its chord taken or
//! given back. Windows never saw it held, so its auto-repeat would type into
//! whatever the chord opened. It is swallowed until it comes up, the person
//! presses another key, or it falls silent: its release went where no hook
//! hears it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeldOver {
    vk: u32,
    /// When it was last heard, on the clock of the key events.
    heard_at: u32,
    /// The silence, in milliseconds, after which it is taken for released.
    silent_after: u16,
}

impl HeldOver {
    pub(super) fn new(vk: u32, now: u32, silent_after: u16) -> HeldOver {
        HeldOver { vk, heard_at: now, silent_after }
    }
}

/// Whether the event of `vk` at `now` is one of the key `held` over, which
/// nothing else may see. Forgets the key when that ends. An `injected` press of
/// another key, which a program sent, does not end it.
pub(super) fn swallows(held: &mut Option<HeldOver>, vk: u32, down: bool, injected: bool, now: u32) -> bool {
    let Some(key) = held else {
        return false;
    };
    // Negative when the event is older than the last one heard: no silence.
    let since = now.wrapping_sub(key.heard_at) as i32;
    if since > i32::from(key.silent_after) {
        *held = None;
        return false;
    }
    if vk != key.vk {
        if down && !injected {
            *held = None;
        }
        return false;
    }
    if down {
        if since > 0 {
            key.heard_at = now;
        }
    } else {
        *held = None;
    }
    true
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::HeldOver;

    const V: u32 = 0x56;
    const WAIT: u16 = 1_200;

    fn held_at(now: u32) -> Option<HeldOver> {
        Some(HeldOver::new(V, now, WAIT))
    }

    /// An event of the person's own keyboard.
    fn swallows(held: &mut Option<HeldOver>, vk: u32, down: bool, now: u32) -> bool {
        super::swallows(held, vk, down, false, now)
    }

    #[test]
    fn its_repeats_and_its_release_are_swallowed_and_the_next_press_is_not() {
        let mut held = held_at(1000);
        for now in [1500, 1530, 1560, 4000] {
            let mut late = held;
            assert_eq!(swallows(&mut held, V, true, now), now < 4000, "{now}");
            assert_eq!(swallows(&mut late, V, false, now), now < 4000, "{now}");
            assert_eq!(late, None);
        }
        assert!(!swallows(&mut held, V, true, 4010), "a press of its own");
    }

    #[test]
    fn however_long_it_is_held_it_types_nothing() {
        let mut held = held_at(0);
        assert!((1..400).all(|repeat| swallows(&mut held, V, true, repeat * 33)));
        assert!(swallows(&mut held, V, false, 400 * 33));
        assert_eq!(held, None);
    }

    #[test]
    fn another_key_pressed_ends_it_and_one_let_go_does_not() {
        let mut held = held_at(0);
        assert!(!swallows(&mut held, 0xA0, false, 10), "a modifier let go passes");
        assert!(swallows(&mut held, V, true, 20));
        assert!(!swallows(&mut held, 0x41, true, 30));
        assert_eq!(held, None);
        assert!(!swallows(&mut held, V, false, 40));
    }

    #[test]
    fn the_clock_may_wrap_while_it_is_held() {
        let mut held = held_at(u32::MAX - 5);
        assert!(swallows(&mut held, V, true, 20));
        assert!(!swallows(&mut held, V, true, 21 + u32::from(WAIT)));
    }

    #[test]
    fn a_key_filter_keys_repeats_slowly_is_still_held() {
        let mut held = Some(HeldOver::new(V, 0, 2_200));
        assert!(swallows(&mut held, V, true, 2_000), "its first repeat");
        assert!(swallows(&mut held, V, true, 4_100));
        assert!(!swallows(&mut held, V, true, 6_301));
    }

    #[test]
    fn a_key_a_program_presses_does_not_end_it() {
        let mut held = held_at(0);
        assert!(!super::swallows(&mut held, 0x11, true, true, 10), "it passes");
        assert!(swallows(&mut held, V, true, 20));
        assert!(!swallows(&mut held, 0x11, true, 30));
        assert_eq!(held, None, "the person's own does");
    }

    #[test]
    fn an_event_older_than_the_last_is_no_silence_and_moves_nothing_back() {
        let mut held = held_at(5000);
        assert!(swallows(&mut held, V, true, 4000));
        assert!(swallows(&mut held, V, true, 5000 + u32::from(WAIT)), "counted from the latest one heard");
        assert!(swallows(&mut held, V, false, 100));
        assert_eq!(held, None);
    }
}
