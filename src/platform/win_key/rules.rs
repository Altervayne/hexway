//! What the Windows key hook takes, as a pure state machine over the key
//! events it sees, tested without Windows (WK-1, WK-2, WK-4, WK-5, WK-9,
//! WK-14): a solo Win tap is Hexway's Start when the person chose it; a Win
//! chord is swallowed only when Hexway takes it; every other key passes
//! untouched, Ctrl+Esc first. Only Hexway's own injected keys are ignored;
//! an on-screen keyboard's keys count like real ones.

// -- Crate Imports --
pub use super::chords::{WinChord, WinChordMods};
pub use super::key_config::WinKeyConfig;
use super::chords::{DIGIT_BASE, PendingKey, VK_B, VK_T, VK_V, VK_X};
use super::held_over::{HeldOver, swallows};

/// `VK_LWIN` / `VK_RWIN`.
pub const VK_LWIN: u32 = 0x5B;
pub const VK_RWIN: u32 = 0x5C;
pub(super) const VK_SHIFT: u32 = 0x10;
pub(super) const VK_CONTROL: u32 = 0x11;
pub(super) const VK_MENU: u32 = 0x12;

/// One key event, as the hook decodes it. `ours` marks Hexway's own injected
/// keys, whichever thread sent them; an on-screen keyboard's still count.
/// `win_held` is whether Windows itself reports a Windows key down at this
/// event. `already_down` is whether Windows already had this key down before a
/// press: the repeat of a key held from before the hold, whose press the system
/// saw and whose release it must see.
/// `modifiers_down` is which of Shift, Ctrl and Alt Windows already had down
/// at a Win press that starts a hold: held from before, they count as held.
/// `time` is the event's own, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookKey {
    pub vk: u32,
    pub down: bool,
    pub ours: bool,
    pub win_held: bool,
    pub already_down: bool,
    pub modifiers_down: WinChordMods,
    pub time: u32,
}

/// Whether the hook takes anything right now: false while an excluded app is
/// in front (WK-8), and while both switches are off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookGate {
    pub take: bool,
}

/// What the hook does with the event, and what it must do besides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookDirective {
    /// Let the event reach the rest of the system.
    Pass,
    /// Swallow the event: nothing else sees it.
    Swallow,
    /// Swallow the event, mask the Windows key release, then deliver `chords`.
    TakeChord(Vec<WinChord>),
    /// Let the event pass, but first re-inject the key that was held back, so
    /// a chord key followed by another key is never lost.
    FlushInject(InjectedKey),
}

/// A key the hook swallowed earlier and now puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InjectedKey {
    pub vk: u32,
}

/// The hook's state between key events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookRules {
    /// The Windows key is down and was taken on its way down.
    win_down: bool,
    /// Which Windows key came up last: the one a taken chord releases, the
    /// other may still be down.
    win_vk: u32,
    /// A key other than the swallowed chord key went down while Win was held:
    /// the hold is a Windows chord and its release must pass unmasked.
    chord_used: bool,
    /// A chord key swallowed, waiting for Win's release or a flush.
    pending: Option<PendingKey>,
    /// That key came up again while Win was still held.
    pending_up: bool,
    /// A chord's key that was still down as Win came up.
    held_over: Option<HeldOver>,
    /// The modifiers held now, as the chord keys read them.
    modifiers: WinChordMods,
    /// A flushed chord key whose release still has to be swallowed, so the
    /// injected pair is not left unmatched by a stray physical release.
    flushed_up: Option<u32>,
}

impl HookRules {
    /// Fold one key event. `gate` is read fresh by the caller for the events
    /// that need it: Windows keys and chord keys.
    pub fn on_key(
        &mut self,
        key: HookKey,
        config: &WinKeyConfig,
        gate: HookGate,
    ) -> HookDirective {
        if key.ours {
            return HookDirective::Pass;
        }
        if self.win_down && !is_win(key.vk) && !key.win_held {
            self.drop_stale_hold();
        }
        if is_modifier(key.vk) {
            self.track_modifier(key);
            return HookDirective::Pass;
        }
        if is_win(key.vk) {
            return self.on_win(key, config, gate);
        }
        self.on_other(key, config, gate)
    }

    fn on_win(&mut self, key: HookKey, config: &WinKeyConfig, gate: HookGate) -> HookDirective {
        if key.down {
            self.held_over = None;
            if !gate.take {
                return HookDirective::Pass;
            }
            // Modifiers are seen only while Win is down: a press before Win's
            // and a release after it never arrive, so each hold starts from
            // Windows' own state at its press, and a repeat keeps it.
            if !self.win_down {
                self.modifiers = key.modifiers_down;
                self.flushed_up = None;
            }
            self.win_down = true;
            self.chord_used = false;
            self.pending = None;
            self.pending_up = false;
            return HookDirective::Pass;
        }
        if !self.win_down {
            return HookDirective::Pass;
        }
        (self.win_down, self.win_vk) = (false, key.vk);
        // Windows never registered this press (another hook swallowed it), so
        // its release is no tap and no chord of Hexway's.
        if !gate.take || !key.win_held {
            return match self.pending.take() {
                Some(pending) => self.give_back(pending, key.time, config),
                None => HookDirective::Pass,
            };
        }
        if self.chord_used {
            return HookDirective::Pass;
        }
        if let Some(pending) = self.pending.take() {
            if !config.shortcuts || (pending == PendingKey::ClipboardHistory && !config.clipboard) {
                return self.give_back(pending, key.time, config);
            }
            let chord = match pending {
                PendingKey::Digit(number) => WinChord::Number(number, self.modifiers),
                PendingKey::Tray => WinChord::Tray,
                PendingKey::Taskbar => WinChord::Taskbar,
                PendingKey::QuickLink => WinChord::QuickLink,
                PendingKey::ClipboardHistory => WinChord::ClipboardHistory,
            };
            self.hold_over(pending, key.time, config);
            return HookDirective::TakeChord(vec![chord]);
        }
        if config.open_start {
            return HookDirective::TakeChord(vec![WinChord::Start]);
        }
        HookDirective::Pass
    }

    /// Put a chord key back into the system as Win comes up. Windows gets a
    /// whole press of it, so what is left of the real one types nothing.
    fn give_back(&mut self, pending: PendingKey, now: u32, config: &WinKeyConfig) -> HookDirective {
        self.hold_over(pending, now, config);
        HookDirective::FlushInject(InjectedKey { vk: pending.vk() })
    }

    /// Follow a chord key still down as Win comes up.
    fn hold_over(&mut self, pending: PendingKey, now: u32, config: &WinKeyConfig) {
        self.held_over = (!self.pending_up).then(|| HeldOver::new(pending.vk(), now, config.repeat_wait));
    }

    fn on_other(&mut self, key: HookKey, config: &WinKeyConfig, gate: HookGate) -> HookDirective {
        if let Some(flushed) = self.flushed_up {
            if !key.down && key.vk == flushed {
                self.flushed_up = None;
                return HookDirective::Swallow;
            }
        }
        if !self.win_down || !gate.take {
            return HookDirective::Pass;
        }
        if let Some(pending) = self.pending {
            if key.vk == pending.vk() {
                self.pending_up = !key.down;
                return HookDirective::Swallow;
            }
            if !key.down {
                return HookDirective::Pass;
            }
            self.pending = None;
            self.pending_up = false;
            self.chord_used = true;
            self.flushed_up = Some(pending.vk());
            return HookDirective::FlushInject(InjectedKey { vk: pending.vk() });
        }
        if !key.down {
            return HookDirective::Pass;
        }
        // A key held from before the hold is no chord key: the system saw its
        // press, so its repeats and its release pass like any other key's.
        if config.shortcuts && !key.already_down {
            if let Some(number) = digit(key.vk) {
                self.pending = Some(PendingKey::Digit(number));
                return HookDirective::Swallow;
            }
            if key.vk == VK_B {
                self.pending = Some(PendingKey::Tray);
                return HookDirective::Swallow;
            }
            if key.vk == VK_T {
                self.pending = Some(PendingKey::Taskbar);
                return HookDirective::Swallow;
            }
            // Win+X and Win+V with a modifier stay Windows'.
            let alone = self.modifiers == WinChordMods::default();
            if key.vk == VK_X && config.quick_link && alone {
                self.pending = Some(PendingKey::QuickLink);
                return HookDirective::Swallow;
            }
            if key.vk == VK_V && config.clipboard && alone {
                self.pending = Some(PendingKey::ClipboardHistory);
                return HookDirective::Swallow;
            }
        }
        self.chord_used = true;
        HookDirective::Pass
    }

    fn track_modifier(&mut self, key: HookKey) {
        let set = |slot: &mut bool| *slot = key.down;
        // The hook reports each side's own key: VK_LSHIFT and VK_RSHIFT, and so on.
        match key.vk {
            VK_SHIFT | 0xA0 | 0xA1 => set(&mut self.modifiers.shift),
            VK_CONTROL | 0xA2 | 0xA3 => set(&mut self.modifiers.control),
            VK_MENU | 0xA4 | 0xA5 => set(&mut self.modifiers.alt),
            _ => {}
        }
    }

    /// Forget a hold whose Win release never arrived (the lock screen takes
    /// it). The pending key was a chord, not text, so it is dropped, not
    /// flushed.
    fn drop_stale_hold(&mut self) {
        *self = HookRules { win_vk: self.win_vk, ..HookRules::default() };
    }

    /// The pending chord key's name for the trace: `None` or `Some(Tray)`.
    pub fn pending_label(&self) -> String {
        format!("{:?}", self.pending)
    }

    /// Which Windows key a masked release re-injects.
    pub fn win_vk(&self) -> u32 {
        self.win_vk
    }

    /// Whether the Windows key is down and tracked.
    pub fn win_down(&self) -> bool {
        self.win_down
    }

    /// Whether a chord's key may still be down.
    pub(super) fn holds_over(&self) -> bool {
        self.held_over.is_some()
    }

    /// Whether an event of `vk`, with Win up, is the chord key's: nothing
    /// else may see it. `injected`: a program sent it.
    pub(super) fn swallows_held_over(&mut self, vk: u32, down: bool, injected: bool, time: u32) -> bool {
        swallows(&mut self.held_over, vk, down, injected, time)
    }
}

fn is_win(vk: u32) -> bool {
    vk == VK_LWIN || vk == VK_RWIN
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | 0xA0..=0xA5)
}

fn digit(vk: u32) -> Option<u8> {
    (DIGIT_BASE..=DIGIT_BASE + 8).contains(&vk).then(|| (vk - DIGIT_BASE + 1) as u8)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        HookDirective, HookGate, HookKey, HookRules, InjectedKey, VK_B, VK_CONTROL, VK_LWIN,
        VK_RWIN, VK_SHIFT, VK_T, VK_X, WinChord, WinChordMods, WinKeyConfig,
    };

    const PASS: HookDirective = HookDirective::Pass;
    const SWALLOW: HookDirective = HookDirective::Swallow;
    const TAKE: bool = true;
    const NO_MODS: WinChordMods = WinChordMods { shift: false, control: false, alt: false };

    fn down(vk: u32) -> HookKey {
        HookKey { vk, down: true, ours: false, win_held: true, already_down: false, modifiers_down: NO_MODS, time: 0 }
    }

    fn up(vk: u32) -> HookKey {
        HookKey { vk, down: false, ours: false, win_held: true, already_down: false, modifiers_down: NO_MODS, time: 0 }
    }

    /// A key event after Windows' own state lost the Windows key (its release
    /// went to the lock screen).
    fn after_release(vk: u32) -> HookKey {
        HookKey { vk, down: true, ours: false, win_held: false, already_down: false, modifiers_down: NO_MODS, time: 0 }
    }

    fn after_release_up(vk: u32) -> HookKey {
        HookKey { vk, down: false, ours: false, win_held: false, already_down: false, modifiers_down: NO_MODS, time: 0 }
    }

    /// The auto-repeat of a key pressed before the Windows key: its press
    /// already reached the system.
    fn repeat(vk: u32) -> HookKey {
        HookKey { vk, down: true, ours: false, win_held: true, already_down: true, modifiers_down: NO_MODS, time: 0 }
    }

    /// A Win press that starts a hold while Windows already has `held` down.
    fn win_over(vk: u32, held: WinChordMods) -> HookKey {
        HookKey { modifiers_down: held, ..down(vk) }
    }

    fn fresh() -> HookRules {
        HookRules::default()
    }

    fn both() -> WinKeyConfig {
        WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() }
    }

    #[test]
    fn a_solo_win_tap_is_start_and_swallows_the_release_for_the_mask() {
        let mut rules = fresh();
        assert_eq!(rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE }), PASS);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Start])
        );
        assert_eq!(rules.win_vk(), VK_LWIN);
    }

    #[test]
    fn with_both_win_keys_down_the_one_that_came_up_is_the_one_released() {
        for (first, second) in [(VK_LWIN, VK_RWIN), (VK_RWIN, VK_LWIN)] {
            for vk in [None, Some(VK_B), Some(VK_T), Some(VK_X), Some(0x33)] {
                let mut rules = fresh();
                rules.on_key(down(first), &both(), HookGate { take: TAKE });
                rules.on_key(down(second), &both(), HookGate { take: TAKE });
                if let Some(vk) = vk {
                    assert_eq!(rules.on_key(down(vk), &both(), HookGate { take: TAKE }), SWALLOW);
                }
                let taken = rules.on_key(up(first), &both(), HookGate { take: TAKE });
                assert!(matches!(taken, HookDirective::TakeChord(_)), "{vk:?}: {taken:?}");
                assert_eq!(rules.win_vk(), first, "{vk:?}");
                assert_eq!(rules.on_key(up(second), &both(), HookGate { take: TAKE }), PASS, "its own release arrives");
            }
        }
    }

    #[test]
    fn win_with_any_other_key_is_a_windows_chord_and_passes_unmasked() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(0x45), &both(), HookGate { take: TAKE }), PASS, "Win+E passes");
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            PASS,
            "no Start after a chord"
        );
    }

    #[test]
    fn win_number_is_swallowed_and_delivered_with_its_modifiers() {
        let mut rules = fresh();
        rules.on_key(down(VK_RWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_SHIFT), &both(), HookGate { take: TAKE }), PASS);
        assert_eq!(rules.on_key(down(0x33), &both(), HookGate { take: TAKE }), SWALLOW, "swallowed");
        assert_eq!(rules.on_key(up(0x33), &both(), HookGate { take: TAKE }), SWALLOW, "its release too");
        assert_eq!(
            rules.on_key(up(VK_RWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(
                3,
                WinChordMods { shift: true, control: false, alt: false }
            )])
        );
    }

    #[test]
    fn win_b_and_win_t_are_the_tray_and_the_windows_section() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_B), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Tray])
        );
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_T), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Taskbar])
        );
    }

    #[test]
    fn plain_win_x_is_the_quick_link_menu_and_any_other_win_x_stays_windows() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(rules.on_key(up(VK_X), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::QuickLink])
        );
        // The left Shift, as the hook reports it, held with it.
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0xA0), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), PASS, "Win+Shift+X passes");
        assert_eq!(rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }), PASS);
        // Shift let go after Win: the next hold is plain again.
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), SWALLOW, "a new hold starts clear");
        let mut rules = fresh();
        rules.on_key(down(VK_RWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0xA1), &both(), HookGate { take: TAKE });
        rules.on_key(down(VK_RWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), PASS, "Win's repeat keeps Shift");
        // No Start button shown, or the shortcuts Windows'.
        let no_start = WinKeyConfig { quick_link: false, ..both() };
        let windows = WinKeyConfig { shortcuts: false, ..both() };
        for config in [no_start, windows] {
            let mut rules = fresh();
            rules.on_key(down(VK_LWIN), &config, HookGate { take: TAKE });
            assert_eq!(rules.on_key(down(VK_X), &config, HookGate { take: TAKE }), PASS, "{config:?}");
            assert_eq!(rules.on_key(up(VK_LWIN), &config, HookGate { take: TAKE }), PASS, "{config:?}");
        }
    }

    #[test]
    fn a_number_followed_by_another_key_flushes_the_digit_and_loses_nothing() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0x31), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(down(0x45), &both(), HookGate { take: TAKE }),
            HookDirective::FlushInject(InjectedKey { vk: 0x31 }),
            "the held-back 1 goes back before the E"
        );
        assert_eq!(rules.on_key(up(0x31), &both(), HookGate { take: TAKE }), SWALLOW, "no stray release");
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            PASS,
            "the hold became a Windows chord"
        );
    }

    #[test]
    fn with_only_start_on_the_numbers_are_windows_and_still_block_start() {
        let mut rules = fresh();
        let start_only = WinKeyConfig { open_start: true, shortcuts: false, quick_link: false, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        rules.on_key(down(VK_LWIN), &start_only, HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(0x33), &start_only, HookGate { take: TAKE }), PASS, "Win+3 passes");
        assert_eq!(
            rules.on_key(up(VK_LWIN), &start_only, HookGate { take: TAKE }),
            PASS,
            "not a solo tap: no Start"
        );
    }

    #[test]
    fn with_only_shortcuts_on_a_solo_tap_is_windows_start() {
        let mut rules = fresh();
        let shortcuts_only = WinKeyConfig { open_start: false, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        rules.on_key(down(VK_LWIN), &shortcuts_only, HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &shortcuts_only, HookGate { take: TAKE }),
            PASS,
            "Windows' Start opens, unmasked"
        );
    }

    #[test]
    fn the_gate_off_passes_everything_and_gives_the_pending_key_back() {
        let mut rules = fresh();
        assert_eq!(rules.on_key(down(VK_LWIN), &both(), HookGate { take: false }), PASS, "untracked");
        assert_eq!(rules.on_key(up(VK_LWIN), &both(), HookGate { take: false }), PASS);
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0x35), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: false }),
            HookDirective::FlushInject(InjectedKey { vk: 0x35 }),
            "a swallowed digit is never lost when the gate closes"
        );
    }

    #[test]
    fn repeats_of_a_chord_key_swallow_once_and_ctrl_esc_is_never_taken() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        for _ in 0..3 {
            assert_eq!(rules.on_key(down(0x32), &both(), HookGate { take: TAKE }), SWALLOW, "swallowed");
        }
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(2, WinChordMods::default())]),
            "one chord however often the key repeats"
        );
        // Ctrl+Esc: no Win key involved at all.
        let mut rules = fresh();
        assert_eq!(rules.on_key(down(VK_CONTROL), &both(), HookGate { take: TAKE }), PASS);
        assert_eq!(rules.on_key(down(0x1B), &both(), HookGate { take: TAKE }), PASS);
        assert_eq!(rules.on_key(up(0x1B), &both(), HookGate { take: TAKE }), PASS);
    }

    #[test]
    fn hexways_own_injected_keys_are_ignored_and_never_count() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        let ours = HookKey { ours: true, ..down(VK_CONTROL) };
        assert_eq!(rules.on_key(ours, &both(), HookGate { take: TAKE }), PASS);
        assert_eq!(rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Start]),
            "the mask's injected modifiers did not make the tap a chord");
    }

    #[test]
    fn a_win_release_lost_to_the_lock_screen_never_swallows_b_t_x_or_digits() {
        for vk in [VK_B, VK_T, VK_X, 0x33] {
            let mut rules = fresh();
            rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
            rules.on_key(down(0x4C), &both(), HookGate { take: TAKE });
            assert_eq!(rules.on_key(after_release(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x}");
            assert_eq!(rules.on_key(after_release_up(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x}");
            assert!(!rules.win_down(), "{vk:#x}");
        }
    }

    #[test]
    fn a_stale_hold_drops_its_pending_key_instead_of_typing_it() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_B), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(rules.pending_label(), "Some(Tray)");
        assert_eq!(rules.on_key(after_release(0x41), &both(), HookGate { take: TAKE }), PASS, "not flushed");
        assert_eq!(rules.pending_label(), "None");
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Start]),
            "the next solo tap is a plain Start"
        );
    }

    #[test]
    fn an_unregistered_win_release_flushes_the_pending_key_and_a_stale_release_of_it_passes() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(VK_B), &both(), HookGate { take: TAKE });
        let win_up = after_release_up(VK_LWIN);
        assert_eq!(
            rules.on_key(win_up, &both(), HookGate { take: TAKE }),
            HookDirective::FlushInject(InjectedKey { vk: VK_B }),
            "Windows never saw the press: the held-back key goes back"
        );
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(VK_B), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(after_release_up(VK_B), &both(), HookGate { take: TAKE }), PASS);
        assert!(!rules.win_down());
    }

    #[test]
    fn a_win_press_windows_never_registered_is_never_a_tap_or_a_chord() {
        let win_up = after_release_up(VK_LWIN);
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(win_up, &both(), HookGate { take: TAKE }), PASS, "no Start");
        assert!(!rules.win_down());
        for (vk, expected) in [(VK_B, 0x42), (VK_T, 0x54), (VK_X, 0x58), (0x33, 0x33)] {
            let mut rules = fresh();
            rules.on_key(down(VK_RWIN), &both(), HookGate { take: TAKE });
            assert_eq!(rules.on_key(down(vk), &both(), HookGate { take: TAKE }), SWALLOW);
            assert_eq!(
                rules.on_key(win_up, &both(), HookGate { take: TAKE }),
                HookDirective::FlushInject(InjectedKey { vk: expected }),
                "{vk:#x}"
            );
            assert!(!rules.win_down());
        }
    }

    #[test]
    fn a_stale_hold_clears_its_modifiers() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0xA0), &both(), HookGate { take: TAKE });
        rules.on_key(after_release(0x41), &both(), HookGate { take: TAKE });
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }),
            SWALLOW,
            "Quick Link, not Win+Shift+X"
        );
    }

    #[test]
    fn a_chord_key_held_from_before_win_passes_its_repeats_and_its_release() {
        for vk in [VK_B, VK_T, VK_X, 0x33] {
            // Released while Win is still held.
            let mut rules = fresh();
            rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
            assert_eq!(rules.on_key(repeat(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} repeat");
            assert_eq!(rules.on_key(up(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} is not left down");
            assert_eq!(rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} no chord");
            // Released after Win.
            let mut rules = fresh();
            rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
            assert_eq!(rules.on_key(repeat(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} repeat");
            assert_eq!(rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} no chord");
            assert_eq!(rules.on_key(up(vk), &both(), HookGate { take: TAKE }), PASS, "{vk:#x} is not left down");
        }
        // A fresh press of the same key in the next hold is Hexway's again.
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(repeat(VK_B), &both(), HookGate { take: TAKE });
        rules.on_key(up(VK_B), &both(), HookGate { take: TAKE });
        rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_B), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Tray])
        );
    }

    #[test]
    fn a_new_hold_forgets_an_old_flushed_release() {
        let mut rules = fresh();
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0x31), &both(), HookGate { take: TAKE });
        rules.on_key(up(0x31), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(down(0x45), &both(), HookGate { take: TAKE }),
            HookDirective::FlushInject(InjectedKey { vk: 0x31 })
        );
        rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(0x31), &both(), HookGate { take: TAKE }), PASS);
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(up(0x31), &both(), HookGate { take: TAKE }), PASS, "its release is not swallowed");
    }

    #[test]
    fn a_modifier_held_from_before_win_counts_for_the_chord() {
        let shift = WinChordMods { shift: true, ..NO_MODS };
        let mut rules = fresh();
        rules.on_key(win_over(VK_LWIN, shift), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(0x33), &both(), HookGate { take: TAKE }), SWALLOW);
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(3, shift)]),
            "Shift held, then Win+3, is Win+Shift+3"
        );
        // Ctrl or Alt held from before makes Win+X Windows'.
        for held in [WinChordMods { control: true, ..NO_MODS }, WinChordMods { alt: true, ..NO_MODS }] {
            let mut rules = fresh();
            rules.on_key(win_over(VK_RWIN, held), &both(), HookGate { take: TAKE });
            assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), PASS, "{held:?}");
            assert_eq!(rules.on_key(up(VK_RWIN), &both(), HookGate { take: TAKE }), PASS, "{held:?}");
        }
    }

    #[test]
    fn a_modifier_held_from_before_win_and_let_go_during_the_hold_no_longer_counts() {
        let held = WinChordMods { shift: true, control: true, alt: false };
        let mut rules = fresh();
        rules.on_key(win_over(VK_LWIN, held), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(up(0xA0), &both(), HookGate { take: TAKE }), PASS, "its release reaches the system");
        rules.on_key(down(0x35), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(5, WinChordMods { control: true, ..NO_MODS })]),
            "Ctrl still held, Shift let go"
        );
        let mut rules = fresh();
        rules.on_key(win_over(VK_LWIN, WinChordMods { alt: true, ..NO_MODS }), &both(), HookGate { take: TAKE });
        rules.on_key(up(0xA5), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), SWALLOW, "plain Win+X again");
    }

    #[test]
    fn win_repeats_keep_the_modifiers_read_at_its_press_and_a_new_hold_reads_them_again() {
        let shift = WinChordMods { shift: true, ..NO_MODS };
        let mut rules = fresh();
        rules.on_key(win_over(VK_LWIN, shift), &both(), HookGate { take: TAKE });
        // A repeat is no new hold: the hook reads nothing for it.
        rules.on_key(down(VK_LWIN), &both(), HookGate { take: TAKE });
        rules.on_key(down(0x32), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(2, shift)])
        );
        // Shift let go between the holds, unseen: the next hold reads it up.
        rules.on_key(win_over(VK_LWIN, NO_MODS), &both(), HookGate { take: TAKE });
        rules.on_key(down(0x32), &both(), HookGate { take: TAKE });
        assert_eq!(
            rules.on_key(up(VK_LWIN), &both(), HookGate { take: TAKE }),
            HookDirective::TakeChord(vec![WinChord::Number(2, NO_MODS)])
        );
    }

    #[test]
    fn a_win_press_the_gate_refuses_reads_no_modifiers_into_the_next_hold() {
        let mut rules = fresh();
        let all = WinChordMods { shift: true, control: true, alt: true };
        rules.on_key(win_over(VK_LWIN, all), &both(), HookGate { take: false });
        rules.on_key(up(VK_LWIN), &both(), HookGate { take: false });
        rules.on_key(win_over(VK_LWIN, NO_MODS), &both(), HookGate { take: TAKE });
        assert_eq!(rules.on_key(down(VK_X), &both(), HookGate { take: TAKE }), SWALLOW);
    }
}
