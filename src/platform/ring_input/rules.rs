//! What the keyboard hook takes from the app in front, as a pure state
//! machine over the events it sees, tested without Windows. A press is
//! swallowed with its repeats and its release, or passed with them, never
//! half of each, whatever the ring does in between. The one exception is the
//! shortcut: its press went to the hotkey and its release passes, while its
//! repeats are swallowed once a modifier has changed. Hexway's own injected
//! input is ignored; an on-screen keyboard's counts like a real one. While the
//! UI is stalled nothing new is taken.

// -- Crate Imports --
use super::key_id::{KeyId, Keys};
use super::opening_keys::OpeningKeys;
use super::order::{RingOrder, Shortcut};
use super::{RingInput, RingKey};
use crate::platform::masking_key::acts_alone;

/// What a hook does with one event, and what it says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Directive {
    pub(super) swallow: bool,
    pub(super) say: Option<RingInput>,
}

pub(super) const PASS: Directive = Directive { swallow: false, say: None };
const SWALLOW: Directive = Directive { swallow: true, say: None };

pub(super) const VK_SHIFT: u32 = 0x10;
pub(super) const VK_CONTROL: u32 = 0x11;
pub(super) const VK_MENU: u32 = 0x12;
pub(super) const VK_LWIN: u32 = 0x5B;
pub(super) const VK_RWIN: u32 = 0x5C;

/// One key event. `ours` marks Hexway's own injected keys; `stalled` that the
/// UI has not taken what was heard for too long.
#[derive(Clone, Copy, Debug)]
pub(super) struct KeyEvent {
    /// The virtual key, which says what the key means.
    pub(super) key: u32,
    /// The key itself, which pairs its events.
    pub(super) id: KeyId,
    /// When, in milliseconds.
    pub(super) at: u64,
    pub(super) down: bool,
    pub(super) ours: bool,
    pub(super) stalled: bool,
}

/// The main key of a shortcut pressed.
#[derive(Clone, Copy, Debug)]
struct MainKey {
    /// The virtual key it went down as, by which Windows still knows it.
    key: u32,
    id: KeyId,
    /// An event of it was seen, so `id` is no longer the layout's guess.
    seen: bool,
}

impl MainKey {
    /// Whether `event` is this key's, noting what it tells.
    fn is_of(&mut self, event: &KeyEvent) -> bool {
        let same = self.id == event.id || !self.seen && self.key == event.key;
        if same {
            (self.id, self.seen) = (event.id, true);
        }
        same
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct KeyRules {
    ring: u8,
    /// The ring keys swallowed and not yet released.
    held: Keys,
    /// Those of an earlier ring: only their release is still swallowed.
    owed: Keys,
    /// The key last pressed, and when: only that one repeats.
    last: (KeyId, u64),
    main: Option<MainKey>,
    /// The main key's release is still to be seen.
    main_down: bool,
    /// A modifier changed since the main key went down.
    chord_broken: bool,
    /// The shortcut closed the ring, and its modifiers are to be masked.
    mask_due: bool,
    /// Its release was said to this ring.
    released: bool,
    /// Its state was looked at once since the ring opened.
    looked: bool,
    /// A key reached the app, so the ring is closing: nothing more is taken.
    leaving: bool,
    /// The opening click's modifiers still held.
    opening: OpeningKeys,
}

impl KeyRules {
    /// Decide one event. `is_down` is Windows' own state of a key before this
    /// event; it is asked only for a press.
    pub(super) fn on_key(&mut self, event: KeyEvent, order: RingOrder, mut is_down: impl FnMut(u32) -> bool) -> Directive {
        if event.ours {
            return PASS;
        }
        self.follow(order);
        self.mask_due |= self.opening.follow(event.key, event.down, &mut is_down);
        let is_main = self.main.as_mut().is_some_and(|main| main.is_of(&event));
        if !event.down {
            return self.on_release(event.id, is_main, order);
        }
        let repeats = self.last.0 == event.id && event.at.saturating_sub(self.last.1) <= u64::from(order.repeat_gap);
        self.last = (event.id, event.at);
        if let Some(main) = self.main.filter(|_| is_main && self.main_down) {
            if is_down(main.key) {
                return self.on_main_repeat(event.key, order, &mut is_down);
            }
            self.main_down = false;
        }
        let stalled = event.stalled && order.open;
        if self.held.contains(event.id) && repeats {
            if !stalled {
                return SWALLOW;
            }
            // From here the app gets this press whole: a repeat, then its release.
            self.held.remove(event.id);
            return self.pass_and_leave();
        }
        // A fresh press: the release of the last one went by unseen.
        self.held.remove(event.id);
        self.owed.remove(event.id);
        let again = order.shortcut.filter(|shortcut| u32::from(shortcut.key) == event.key);
        // The shortcut pressed again reaches the host as its hotkey.
        if again.is_some_and(|shortcut| matches_modifiers(shortcut, &mut is_down)) && !is_down(event.key) {
            self.main = Some(MainKey { key: event.key, id: event.id, seen: true });
            (self.main_down, self.chord_broken) = (true, false);
            self.mask_due =
                order.open && again.is_some_and(|shortcut| acts_alone(shortcut.control, shortcut.alt, shortcut.shift));
            return PASS;
        }
        if !order.open || self.leaving || is_modifier(event.key) {
            return PASS;
        }
        // A key the app already has down, from before the ring: its repeats
        // and its release stay the app's.
        if is_down(event.key) {
            return PASS;
        }
        // The shortcut's own modifiers are still down until its main key is up.
        // Nor do those still held from the click that opened the ring.
        let chord = !self.main_down
            && [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(|key| !self.opening.takes(key) && is_down(key));
        match ring_key(event.key) {
            Some(key) if !stalled && !chord && self.held.add(event.id) => {
                Directive { swallow: true, say: Some(RingInput::Key(key)) }
            }
            _ => self.pass_and_leave(),
        }
    }

    /// A repeat of the held main key. With the whole chord down it is still
    /// the hotkey's, which Windows does not count again: it must see it, or a
    /// modifier let go after it reads as pressed on its own, and Ctrl+Shift
    /// switches the layout. Once a modifier changed it would be another chord
    /// to the app, such as Ctrl+Q.
    fn on_main_repeat(&mut self, key: u32, order: RingOrder, is_down: &mut impl FnMut(u32) -> bool) -> Directive {
        let whole = order.shortcut.is_some_and(|shortcut| u32::from(shortcut.key) == key && matches_modifiers(shortcut, is_down));
        self.chord_broken |= !whole;
        if self.chord_broken { SWALLOW } else { PASS }
    }

    fn on_release(&mut self, id: KeyId, is_main: bool, order: RingOrder) -> Directive {
        let swallow = self.held.remove(id) | self.owed.remove(id);
        self.main_down &= !is_main;
        let say = if is_main { self.say_release(order, RingInput::ShortcutReleased(None)) } else { None };
        Directive { swallow, say }
    }

    /// Look whether the shortcut's main key came up unheard. On the ring's
    /// first look it did before the hook was in, which is a tap; later the
    /// hook was gone meanwhile, and where the pointer was is not known.
    pub(super) fn look(&mut self, order: RingOrder, mut is_down: impl FnMut(u32) -> bool) -> Option<RingInput> {
        self.follow(order);
        self.opening.prune(&mut is_down);
        let first = !std::mem::replace(&mut self.looked, true);
        self.main.filter(|main| self.main_down && !is_down(main.key))?;
        self.main_down = false;
        self.say_release(order, if first { RingInput::ShortcutWasUp } else { RingInput::ShortcutReleased(None) })
    }

    /// Whether the shortcut's modifiers are to be masked now. Said once per
    /// press.
    pub(super) fn take_mask(&mut self) -> bool {
        std::mem::take(&mut self.mask_due)
    }

    /// Whether the hook's thread has something to do outside the callback.
    pub(super) fn owes_mask(&self) -> bool {
        self.mask_due
    }

    /// `release`, said once per ring.
    fn say_release(&mut self, order: RingOrder, release: RingInput) -> Option<RingInput> {
        let first = order.open && order.by_shortcut && order.shortcut.is_some() && !self.released;
        self.released |= first;
        first.then_some(release)
    }

    /// Whether a press still waits for its release: a swallowed one, the
    /// shortcut's, or a modifier of the click.
    pub(super) fn holds(&self) -> bool {
        !self.held.is_empty() || !self.owed.is_empty() || self.main_down || self.opening.holds()
    }

    /// Forget the held keys: their releases may have gone by. Not the
    /// shortcut's, as `look` asks Windows for it.
    pub(super) fn forget(&mut self) {
        (self.held, self.owed) = (Keys::default(), Keys::default());
    }

    fn follow(&mut self, order: RingOrder) {
        if self.ring == order.ring {
            return;
        }
        // The shortcut's own press ended every other key's repeats, so what
        // comes next is a fresh press. A side button's press does not.
        let mut fresh = KeyRules { ring: order.ring, last: self.last, opening: order.opening, ..KeyRules::default() };
        (fresh.held, fresh.owed) = (self.held, self.owed);
        (fresh.main, fresh.main_down) = (self.main, self.main_down);
        if let Some(shortcut) = order.shortcut.filter(|_| order.by_shortcut) {
            self.held.iter().for_each(|key| {
                fresh.owed.add(key);
            });
            fresh.held = Keys::default();
            fresh.main = Some(MainKey { key: u32::from(shortcut.key), id: shortcut.id, seen: false });
            fresh.main_down = true;
        }
        *self = fresh;
    }

    fn pass_and_leave(&mut self) -> Directive {
        let say = (!self.leaving).then_some(RingInput::OtherKey);
        self.leaving = true;
        Directive { swallow: false, say }
    }
}

/// The ring key a virtual key is.
fn ring_key(key: u32) -> Option<RingKey> {
    Some(match key {
        0x08 => RingKey::Backspace,
        0x0D => RingKey::Enter,
        0x1B => RingKey::Escape,
        0x25 => RingKey::Left,
        0x26 => RingKey::Up,
        0x27 => RingKey::Right,
        0x28 => RingKey::Down,
        0x31..=0x38 => RingKey::Digit((key - 0x30) as u8),
        0x61..=0x68 => RingKey::Digit((key - 0x60) as u8),
        _ => return None,
    })
}

/// Shift, Ctrl and Alt, either side. The Windows key is not one here: under
/// an open ring it is a key of its own and closes it.
fn is_modifier(key: u32) -> bool {
    matches!(key, VK_SHIFT | VK_CONTROL | VK_MENU | 0xA0..=0xA5)
}

/// Whether exactly the shortcut's modifiers are down, as a hotkey asks.
fn matches_modifiers(shortcut: Shortcut, is_down: &mut impl FnMut(u32) -> bool) -> bool {
    is_down(VK_CONTROL) == shortcut.control
        && is_down(VK_MENU) == shortcut.alt
        && is_down(VK_SHIFT) == shortcut.shift
        && !is_down(VK_LWIN)
        && !is_down(VK_RWIN)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        KeyEvent, KeyId, KeyRules, RingOrder, Shortcut, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, ring_key,
    };
    use crate::platform::ring_input::button_rules::Keys;
    use crate::platform::ring_input::opening_keys::OpeningKeys;
    use crate::platform::ring_input::{RingInput, RingKey};
    use crate::platform::win_key::{HookDirective, HookGate, HookKey, HookRules, WinChord, WinChordMods, WinKeyConfig};

    const Q: u32 = 0x51;
    const ENTER: u32 = 0x0D;
    const ESCAPE: u32 = 0x1B;
    const DOWN_ARROW: u32 = 0x28;
    const THREE: u32 = 0x33;
    const LETTER: u32 = 0x48;
    /// A key no virtual key of these tests has: every other one's scan code is
    /// its virtual key.
    const Q_KEY: u32 = 0x110;
    const A: u32 = 0x41;
    const RELEASED: RingInput = RingInput::ShortcutReleased(None);

    /// Every virtual key.
    const EVERY_KEY: std::ops::RangeInclusive<u32> = 1..=0xFE;

    fn scan(code: u32) -> KeyId {
        KeyId::of(0, code, false)
    }

    /// The key `key` comes from on the tests' keyboard.
    fn key_of(key: u32) -> KeyId {
        scan(if key == Q { Q_KEY } else { key })
    }

    /// Ctrl+Alt+Q.
    fn shortcut() -> Shortcut {
        Shortcut { key: Q as u8, id: scan(Q_KEY), control: true, alt: true, shift: false }
    }

    fn open() -> RingOrder {
        RingOrder { ring: 1, open: true, shortcut: Some(shortcut()), by_shortcut: true, repeat_gap: 1200, ..RingOrder::default() }
    }

    fn closed() -> RingOrder {
        RingOrder { open: false, ..open() }
    }

    /// The key that stands for both sides of the modifier `key`.
    fn either_side(key: u32) -> u32 {
        match key {
            0xA0 | 0xA1 => VK_SHIFT,
            0xA2 | 0xA3 => VK_CONTROL,
            0xA4 | 0xA5 => VK_MENU,
            _ => key,
        }
    }

    /// Whether a swallowed key's release is still to be swallowed.
    fn owes(rules: &KeyRules) -> bool {
        !rules.held.is_empty() || !rules.owed.is_empty()
    }

    /// The hook's rules over a keyboard and an app in front: what the app and
    /// Windows' own key state saw is what the hook passed.
    #[derive(Default)]
    struct Desk {
        rules: KeyRules,
        /// The keys Windows reports down.
        down: Vec<u32>,
        stalled: bool,
        /// The moment, in milliseconds.
        now: u64,
        /// What reached the app: the key, and whether it was a press.
        app: Vec<(u32, bool)>,
        said: Vec<RingInput>,
    }

    impl Desk {
        /// A desk with `down` held from before the ring.
        fn with_down(down: &[u32]) -> Desk {
            Desk { down: down.to_vec(), ..Desk::default() }
        }

        /// The desk of a ring left open by a tap, the modifiers up too.
        fn tapped() -> Desk {
            let mut desk = Desk::with_down(&[Q]);
            desk.release(Q, open());
            desk.app.clear();
            desk.said.clear();
            desk
        }

        fn event(&mut self, key: u32, down: bool, order: RingOrder) {
            self.event_of(key_of(key), key, down, order);
        }

        /// An event of the key `id`, which the layout calls `key` now.
        fn event_of(&mut self, id: KeyId, key: u32, down: bool, order: RingOrder) {
            let event = KeyEvent { key, id, at: self.now, down, ours: false, stalled: self.stalled };
            let held = self.down.clone();
            let directive = self.rules.on_key(event, order, |key| held.iter().any(|down| *down == key || either_side(*down) == key));
            self.said.extend(directive.say);
            if directive.swallow {
                return;
            }
            self.app.push((key, down));
            self.down.retain(|held| *held != key);
            if down {
                self.down.push(key);
            }
        }

        fn press(&mut self, key: u32, order: RingOrder) {
            self.event(key, true, order);
        }

        fn release(&mut self, key: u32, order: RingOrder) {
            self.event(key, false, order);
        }

        fn stall(&mut self) -> RingOrder {
            self.stalled = true;
            open()
        }

        fn other_key(&mut self) -> RingOrder {
            self.tap(LETTER, open());
            open()
        }

        fn tap(&mut self, key: u32, order: RingOrder) {
            self.press(key, order);
            self.release(key, order);
        }
    }

    #[test]
    fn each_ring_key_is_taken_whole_and_said_once_however_long_it_repeats() {
        let keys = [
            (0x08, RingKey::Backspace),
            (ENTER, RingKey::Enter),
            (ESCAPE, RingKey::Escape),
            (0x25, RingKey::Left),
            (0x26, RingKey::Up),
            (0x27, RingKey::Right),
            (DOWN_ARROW, RingKey::Down),
            (0x31, RingKey::Digit(1)),
            (0x38, RingKey::Digit(8)),
            (0x61, RingKey::Digit(1)),
            (0x68, RingKey::Digit(8)),
        ];
        for (key, named) in keys {
            let mut desk = Desk::tapped();
            desk.press(key, open());
            desk.press(key, open());
            desk.press(key, open());
            assert!(desk.rules.holds());
            desk.release(key, open());
            assert!(!desk.rules.holds());
            assert_eq!(desk.said, [RingInput::Key(named)], "{named:?}");
            assert!(desk.app.is_empty(), "{named:?}");
        }
    }

    #[test]
    fn the_ring_takes_its_seven_keys_and_two_rows_of_eight_digits() {
        assert_eq!(EVERY_KEY.filter(|key| ring_key(*key).is_some()).count(), 7 + 8 + 8);
        for key in [0x30, 0x39, 0x60, 0x69, LETTER, 0x20, 0x09] {
            assert_eq!(ring_key(key), None, "{key:#x}");
        }
    }

    #[test]
    fn every_other_key_reaches_the_app_whole_and_only_a_modifier_leaves_the_ring_open() {
        let modifiers = [VK_SHIFT, VK_CONTROL, VK_MENU, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];
        for key in EVERY_KEY.filter(|key| ring_key(*key).is_none()) {
            // The ring a side button opened has no shortcut.
            let order = RingOrder { by_shortcut: false, ..open() };
            let mut desk = Desk::default();
            desk.tap(key, order);
            assert_eq!(desk.app, [(key, true), (key, false)], "{key:#x}");
            let closes = !modifiers.contains(&key);
            assert_eq!(desk.said, if closes { vec![RingInput::OtherKey] } else { Vec::new() }, "{key:#x}");
        }
    }

    #[test]
    fn the_shortcut_s_release_is_said_once_and_passed_whichever_finger_lifts_first() {
        for order_of_release in [[Q, 0xA2, 0xA4], [0xA2, Q, 0xA4], [0xA4, 0xA2, Q]] {
            let mut desk = Desk::with_down(&[0xA2, 0xA4, Q]);
            for key in order_of_release {
                // The held main key repeats: neither another key nor a new press.
                if desk.down.contains(&Q) {
                    desk.press(Q, open());
                }
                desk.release(key, open());
            }
            assert_eq!(desk.said, [RELEASED]);
            // The one repeat with the chord whole is the hotkey's.
            assert_eq!(desk.app.remove(0), (Q, true));
            assert_eq!(desk.app, order_of_release.map(|key| (key, false)), "no Ctrl+Q nor Alt+Q");
            assert!(desk.down.is_empty() && !desk.rules.holds());
        }
    }

    #[test]
    fn the_held_main_key_s_repeats_stay_swallowed_after_another_key_a_stall_or_the_ring_s_end() {
        for ends in [Desk::stall as fn(&mut Desk) -> RingOrder, Desk::other_key, |_| closed()] {
            let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
            let order = ends(&mut desk);
            desk.release(VK_MENU, order);
            desk.app.clear();
            for _ in 0..3 {
                desk.now += 5_000;
                desk.press(Q, order);
            }
            assert!(desk.app.is_empty(), "Ctrl+Q is not the app's");
            assert!(desk.rules.holds(), "the hook stays for it");
            desk.release(Q, order);
            assert_eq!(desk.app, [(Q, false)]);
            assert!(!desk.rules.holds());
            desk.press(Q, closed());
            assert_eq!(desk.app.len(), 2, "a new press is the app's");
        }
    }

    #[test]
    fn the_whole_chord_s_repeats_stay_the_hotkey_s_and_neither_close_nor_reach_the_ring() {
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        for order in [open(), open(), closed()] {
            desk.press(Q, order);
        }
        assert_eq!(desk.app, [(Q, true); 3], "Windows takes them as the hotkey");
        assert!(desk.said.is_empty());
        // Alt let go and pressed again: no second hotkey.
        desk.release(VK_MENU, closed());
        desk.press(Q, closed());
        desk.press(VK_MENU, closed());
        desk.app.clear();
        desk.press(Q, closed());
        assert!(desk.app.is_empty());
    }

    #[test]
    fn the_closing_press_held_on_types_nothing_once_a_modifier_is_up() {
        for closes_meanwhile in [open(), closed()] {
            let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
            desk.release(Q, open());
            desk.press(Q, open());
            assert_eq!(desk.app.last(), Some(&(Q, true)), "the hotkey that closes");
            desk.release(VK_CONTROL, closes_meanwhile);
            desk.app.clear();
            (0..6).for_each(|_| desk.press(Q, closed()));
            assert!(desk.app.is_empty(), "Alt+Q is not the app's");
            desk.release(VK_MENU, closed());
            (0..6).for_each(|_| desk.press(Q, closed()));
            assert_eq!(desk.app, [(VK_MENU, false)], "nor is a row of letters");
            assert!(desk.rules.holds(), "the hook stays for it");
            desk.release(Q, closed());
            assert!(!desk.rules.holds());
            assert_eq!(desk.said, [RELEASED]);
        }
    }

    #[test]
    fn the_closing_press_has_its_modifiers_masked_once_when_they_act_alone() {
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        desk.press(Q, open());
        assert!(!desk.rules.take_mask(), "the opening press is the host's to mask");
        desk.release(Q, open());
        desk.press(Q, open());
        assert!(desk.rules.owes_mask() && desk.rules.take_mask());
        desk.press(Q, open());
        assert!(!desk.rules.take_mask(), "not again for its repeats");
        // The masking key itself is Hexway's own: it changes nothing.
        let before = (desk.app.len(), desk.said.len());
        let event = KeyEvent { key: 0xE8, id: KeyId::of(0xE8, 0, false), at: 0, down: true, ours: true, stalled: false };
        assert_eq!(desk.rules.on_key(event, open(), |_| unreachable!()), super::PASS);
        assert_eq!((desk.app.len(), desk.said.len()), before);
        desk.release(VK_MENU, open());
        desk.app.clear();
        desk.press(Q, open());
        assert!(desk.app.is_empty(), "the held key is still followed");

        // Ctrl alone does nothing by itself; a closed ring's press opens one.
        let control = RingOrder { shortcut: Some(Shortcut { alt: false, ..shortcut() }), ..open() };
        for (order, down) in [(control, vec![VK_CONTROL]), (closed(), vec![VK_CONTROL, VK_MENU])] {
            let mut desk = Desk { down, ..Desk::tapped() };
            desk.press(Q, order);
            assert!(!desk.rules.take_mask());
        }
    }

    #[test]
    fn a_layout_switched_while_keys_are_held_changes_no_key() {
        // Seen before the switch or not, the main key is the same key.
        for seen in [true, false] {
            let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
            if seen {
                desk.press(Q, open());
            }
            desk.release(VK_MENU, open());
            desk.app.clear();
            (0..3).for_each(|_| desk.event_of(scan(Q_KEY), A, true, open()));
            assert!(desk.app.is_empty(), "no Ctrl+A");
            desk.event_of(scan(Q_KEY), A, false, open());
            assert_eq!(desk.said, [RELEASED]);
            assert!(!desk.rules.holds());
        }
        // Num Lock turned under a held key of the number pad: 2, then Down.
        let mut desk = Desk::tapped();
        desk.event_of(scan(0x50), 0x62, true, open());
        desk.event_of(scan(0x50), DOWN_ARROW, true, open());
        desk.event_of(scan(0x50), DOWN_ARROW, false, open());
        assert_eq!(desk.said, [RingInput::Key(RingKey::Digit(2))]);
        assert!(desk.app.is_empty() && !owes(&desk.rules));
    }

    #[test]
    fn a_main_key_the_layout_could_not_place_is_known_from_its_first_event() {
        let order = RingOrder { shortcut: Some(Shortcut { id: scan(0x7F), ..shortcut() }), ..open() };
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        desk.press(Q, order);
        desk.release(VK_MENU, order);
        desk.event_of(scan(Q_KEY), A, true, order);
        desk.event_of(scan(Q_KEY), A, false, order);
        assert_eq!(desk.said, [RELEASED]);
        assert_eq!(desk.app, [(Q, true), (VK_MENU, false), (A, false)]);
    }

    #[test]
    fn a_slower_repeat_the_person_set_is_still_a_repeat() {
        let slow = RingOrder { repeat_gap: 2_200, ..open() };
        for (order, said) in [(open(), 2), (slow, 1)] {
            let mut desk = Desk::tapped();
            desk.press(DOWN_ARROW, order);
            desk.now += 2_000;
            desk.press(DOWN_ARROW, order);
            assert_eq!(desk.said.len(), said);
        }
    }

    #[test]
    fn a_main_key_released_unseen_does_not_eat_the_next_press_of_it() {
        // Locked while held: Windows has it up, and no hook heard it.
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        desk.press(Q, open());
        desk.app.clear();
        desk.down.clear();
        desk.press(Q, open());
        assert_eq!((desk.app.as_slice(), desk.said.as_slice()), ([(Q, true)].as_slice(), [RingInput::OtherKey].as_slice()));
    }

    #[test]
    fn a_key_up_before_the_hook_was_in_is_a_tap_and_one_lost_later_has_no_place() {
        let mut rules = KeyRules::default();
        assert_eq!(rules.look(open(), |_| false), Some(RingInput::ShortcutWasUp));
        assert_eq!(rules.look(open(), |_| false), None, "said once");
        assert!(!rules.holds());
        let mut desk = Desk { rules, ..Desk::default() };
        desk.release(Q, open());
        assert!(desk.said.is_empty(), "nor by the key");

        let mut rules = KeyRules::default();
        assert_eq!(rules.look(open(), |key| key == Q), None, "held");
        assert_eq!(rules.look(open(), |_| false), Some(RELEASED));

        let mut rules = KeyRules::default();
        assert_eq!(rules.look(closed(), |_| false), None, "a closed ring is told nothing");
        assert!(!rules.holds());
        let bare = RingOrder { shortcut: None, ..open() };
        assert_eq!(KeyRules::default().look(bare, |_| false), None, "no shortcut to wait for");
    }

    #[test]
    fn the_shortcut_pressed_again_is_left_to_its_hotkey_and_its_bare_key_closes() {
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        desk.release(Q, open());
        desk.said.clear();
        desk.tap(Q, open());
        assert!(desk.said.is_empty(), "the host hears the hotkey");
        desk.down.retain(|key| *key != VK_CONTROL);
        desk.tap(Q, open());
        assert_eq!(desk.said, [RingInput::OtherKey], "Alt+Q is another key");
        for extra in [VK_SHIFT, VK_LWIN, VK_RWIN] {
            let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
            desk.release(Q, open());
            desk.down.push(extra);
            desk.said.clear();
            desk.press(Q, open());
            assert_eq!(desk.said, [RingInput::OtherKey], "{extra:#x} makes it another chord");
        }
    }

    #[test]
    fn the_shortcut_over_a_ring_the_side_button_opened_is_its_hotkey_s_and_its_release_is_not_said() {
        let button = RingOrder { by_shortcut: false, ..open() };
        let mut desk = Desk::default();
        assert_eq!(desk.rules.look(button, |_| false), None, "no key opened it");
        for (key, down) in [(VK_CONTROL, true), (VK_MENU, true), (Q, true), (Q, false), (VK_MENU, false), (VK_CONTROL, false)] {
            desk.event(key, down, button);
        }
        assert_eq!(desk.said, [], "neither another key nor a release");
        assert_eq!(desk.app.len(), 6, "the hotkey sees the whole chord");
        desk.tap(Q, button);
        assert_eq!(desk.said, [RingInput::OtherKey], "its bare key is any other");
    }

    #[test]
    fn a_shortcut_on_a_ring_key_is_the_shortcut_while_held_and_a_ring_key_after() {
        let order = RingOrder { shortcut: Some(Shortcut { key: THREE as u8, ..shortcut() }), ..open() };
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, THREE]);
        desk.press(THREE, order);
        desk.release(THREE, order);
        assert_eq!(desk.said, [RELEASED]);
        assert_eq!(desk.app, [(THREE, true), (THREE, false)], "the hotkey's");
        desk.release(VK_CONTROL, order);
        desk.release(VK_MENU, order);
        desk.tap(THREE, order);
        assert_eq!(desk.said[1..], [RingInput::Key(RingKey::Digit(3))]);
    }

    #[test]
    fn once_a_key_reached_the_app_the_next_ones_do_too_until_another_ring() {
        let mut desk = Desk::default();
        desk.tap(LETTER, open());
        desk.tap(ENTER, open());
        desk.tap(LETTER, open());
        assert_eq!(desk.said, [RingInput::OtherKey], "said once");
        assert_eq!(desk.app.len(), 6);
        let next = RingOrder { ring: 2, ..open() };
        desk.tap(ENTER, next);
        assert_eq!(desk.said[1..], [RingInput::Key(RingKey::Enter)]);
        assert_eq!(desk.app.len(), 6);
    }

    #[test]
    fn a_key_the_app_already_had_down_stays_its_own() {
        for key in [DOWN_ARROW, LETTER] {
            let mut desk = Desk::with_down(&[key]);
            desk.press(key, open());
            desk.release(key, open());
            assert_eq!(desk.app, [(key, true), (key, false)]);
            assert!(desk.said.is_empty(), "a repeat is no new press");
        }
    }

    #[test]
    fn a_key_held_as_the_ring_closes_is_seen_through_and_nothing_new_is_taken() {
        let mut desk = Desk::default();
        desk.press(ENTER, open());
        desk.press(ENTER, closed());
        // The queue may still hold what the closed ring never read.
        desk.stalled = true;
        desk.press(ENTER, closed());
        desk.tap(ESCAPE, closed());
        desk.release(ENTER, closed());
        assert_eq!(desk.app, [(ESCAPE, true), (ESCAPE, false)]);
        assert_eq!(desk.said, [RingInput::Key(RingKey::Enter)]);
        assert!(!owes(&desk.rules));
    }

    #[test]
    fn a_key_whose_release_went_unseen_is_heard_again_by_the_next_ring() {
        let mut desk = Desk::default();
        desk.press(THREE, open());
        let next = RingOrder { ring: 2, ..open() };
        desk.tap(THREE, next);
        assert_eq!(desk.said, [RingInput::Key(RingKey::Digit(3)); 2]);
        assert!(desk.app.is_empty() && !owes(&desk.rules));
    }

    #[test]
    fn a_key_held_from_the_last_ring_has_its_release_swallowed_and_nothing_more() {
        let mut desk = Desk::default();
        desk.press(THREE, open());
        let next = RingOrder { ring: 2, ..open() };
        desk.release(THREE, next);
        assert!(desk.app.is_empty(), "the app saw no press of it");
        assert_eq!(desk.said.len(), 1, "the first ring's");
        // The side button's ring is opened with the key still repeating.
        let mut desk = Desk::tapped();
        desk.press(THREE, open());
        let button = RingOrder { ring: 2, by_shortcut: false, ..open() };
        desk.press(THREE, button);
        desk.release(THREE, button);
        assert_eq!(desk.said.len(), 1);
        assert!(desk.app.is_empty());
    }

    const LEFT_CONTROL: u32 = 0xA2;
    const LEFT_ALT: u32 = 0xA4;
    const LEFT: u32 = 0x25;
    const TAB: u32 = 0x09;

    /// The order of a ring a click with Alt held opened.
    fn clicked() -> RingOrder {
        let alt = Keys { alt: true, ..Keys::default() };
        RingOrder { by_shortcut: false, opening: OpeningKeys::of(alt), ..open() }
    }

    #[test]
    fn the_click_s_modifiers_still_held_leave_its_keys_to_the_ring() {
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        for key in [ESCAPE, LEFT, THREE, ENTER] {
            desk.tap(key, clicked());
        }
        assert_eq!(desk.said.len(), 4);
        assert!(desk.said.iter().all(|said| matches!(said, RingInput::Key(_))), "{:?}", desk.said);
        assert!(desk.app.is_empty(), "no Alt+Esc and no Alt+Left");
    }

    #[test]
    fn a_modifier_pressed_anew_or_beside_the_click_s_makes_a_chord_as_ever() {
        let closes = |desk: &Desk, key: u32| {
            assert_eq!(desk.said, [RingInput::OtherKey]);
            assert!(desk.app.contains(&(key, true)));
        };
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        desk.release(LEFT_ALT, clicked());
        desk.press(LEFT_ALT, clicked());
        desk.tap(ESCAPE, clicked());
        closes(&desk, ESCAPE);
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        desk.tap(TAB, clicked());
        closes(&desk, TAB);
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        desk.press(LEFT_CONTROL, clicked());
        desk.tap(ESCAPE, clicked());
        closes(&desk, ESCAPE);
        // Let go before the hook was in, and pressed again unheard.
        let mut desk = Desk::default();
        desk.press(LEFT_ALT, clicked());
        desk.tap(ESCAPE, clicked());
        closes(&desk, ESCAPE);
    }

    #[test]
    fn each_repeat_of_the_click_s_modifier_is_masked_until_it_is_up_whatever_the_ring_does() {
        let closed = RingOrder { open: false, ..clicked() };
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        assert_eq!(desk.rules.look(clicked(), |_| true), None);
        assert!(desk.rules.holds() && !desk.rules.take_mask(), "the click's own press was masked");
        for order in [clicked(), closed, closed] {
            desk.press(LEFT_ALT, order);
            assert!(desk.rules.take_mask(), "a repeat is masked before the release can come");
        }
        desk.release(LEFT_ALT, closed);
        assert!(!desk.rules.holds() && !desk.rules.take_mask());
        assert!(desk.app.iter().all(|(key, _)| *key == LEFT_ALT) && desk.app.len() == 4, "none of it is taken");
    }

    #[test]
    fn a_click_s_modifier_let_go_unheard_holds_nothing() {
        let mut desk = Desk::with_down(&[LEFT_ALT]);
        assert_eq!(desk.rules.look(clicked(), |_| true), None);
        desk.rules.forget();
        assert!(desk.rules.holds(), "still down, it is still to be masked");
        desk.rules.look(clicked(), |_| false);
        assert!(!desk.rules.holds(), "a lock or another desktop leaves nothing stuck");
        let shift = Keys { shift: true, ..Keys::default() };
        let order = RingOrder { opening: OpeningKeys::of(shift), ..clicked() };
        let mut desk = Desk::with_down(&[0xA0]);
        desk.press(0xA0, order);
        assert!(!desk.rules.take_mask(), "Shift alone does nothing");
    }

    #[test]
    fn a_press_too_late_or_after_another_key_is_no_repeat() {
        let mut desk = Desk::tapped();
        desk.press(DOWN_ARROW, open());
        desk.now += 1_000;
        desk.press(DOWN_ARROW, open());
        assert_eq!(desk.said.len(), 1, "the slowest first repeat");
        desk.now += 5_000;
        desk.press(DOWN_ARROW, open());
        assert_eq!(desk.said.len(), 2, "its release went unseen");
        desk.press(ESCAPE, open());
        desk.press(DOWN_ARROW, open());
        assert_eq!(desk.said.len(), 4, "only the last key pressed repeats");
        // The ring closed: the fresh press is the app's.
        desk.now += 5_000;
        desk.tap(DOWN_ARROW, closed());
        assert_eq!(desk.app, [(DOWN_ARROW, true), (DOWN_ARROW, false)]);
    }

    #[test]
    fn with_the_shortcut_up_a_ring_key_under_ctrl_alt_or_win_is_the_app_s_and_closes() {
        for modifier in [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN] {
            let mut desk = Desk::tapped();
            desk.down.push(modifier);
            desk.tap(DOWN_ARROW, open());
            assert_eq!(desk.said, [RingInput::OtherKey], "{modifier:#x}");
            assert_eq!(desk.app, [(DOWN_ARROW, true), (DOWN_ARROW, false)], "{modifier:#x}");
        }
        let mut desk = Desk::tapped();
        desk.down.push(VK_SHIFT);
        desk.tap(DOWN_ARROW, open());
        assert_eq!(desk.said, [RingInput::Key(RingKey::Down)], "Shift changes nothing");
        // Held, the shortcut's own modifiers are down.
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, Q]);
        desk.tap(DOWN_ARROW, open());
        assert_eq!(desk.said, [RingInput::Key(RingKey::Down)]);
        assert!(desk.app.is_empty());
    }

    #[test]
    fn a_stalled_ui_gives_every_new_press_back_and_closes_the_ring() {
        let mut desk = Desk { stalled: true, ..Desk::default() };
        desk.tap(ENTER, open());
        assert_eq!(desk.app, [(ENTER, true), (ENTER, false)]);
        assert_eq!(desk.said, [RingInput::OtherKey], "never the ring key: the app acted on it");
        desk.stalled = false;
        desk.tap(ENTER, open());
        assert_eq!(desk.app.len(), 4, "the ring is closing");
    }

    #[test]
    fn a_press_taken_before_the_stall_goes_to_the_app_whole_from_its_next_repeat() {
        let mut desk = Desk::default();
        desk.press(ENTER, open());
        desk.stalled = true;
        desk.press(ENTER, open());
        desk.release(ENTER, open());
        assert_eq!(desk.app, [(ENTER, true), (ENTER, false)]);
        let mut desk = Desk::default();
        desk.press(ENTER, open());
        desk.stalled = true;
        desk.release(ENTER, open());
        assert!(desk.app.is_empty(), "no repeat: its release is swallowed too");
    }

    #[test]
    fn hexway_s_own_keys_pass_and_change_nothing() {
        let mut rules = KeyRules::default();
        for (key, down) in [(ENTER, true), (LETTER, true), (Q, false), (VK_LWIN, true)] {
            let event = KeyEvent { key, id: key_of(key), at: 0, down, ours: true, stalled: false };
            let directive = rules.on_key(event, open(), |_| unreachable!("no state is asked"));
            assert!(!directive.swallow && directive.say.is_none());
        }
        assert!(!owes(&rules));
        assert_eq!(rules.look(open(), |key| key != Q), Some(RingInput::ShortcutWasUp), "still waited for");
    }

    #[test]
    fn whatever_the_order_of_events_no_key_is_left_down_in_the_app() {
        // A fixed walk over presses, repeats, releases, stalls and closings.
        let keys = [ENTER, THREE, 0x63, LETTER, Q, VK_CONTROL, ESCAPE];
        let mut seed = 0x2545_F491u32;
        let mut roll = |below: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % below
        };
        for _ in 0..2_000 {
            let mut desk = Desk::default();
            let mut order = open();
            let mut fingers = Vec::new();
            for _ in 0..40 {
                match roll(10) {
                    0 => desk.stalled = !desk.stalled,
                    1 => order.open = !order.open,
                    2 => order.ring += 1,
                    _ => {
                        let key = keys[roll(keys.len() as u32) as usize];
                        if roll(2) == 0 {
                            desk.press(key, order);
                            if !fingers.contains(&key) {
                            fingers.push(key);
                        }
                        } else if fingers.contains(&key) {
                            desk.release(key, order);
                            fingers.retain(|held| *held != key);
                        }
                    }
                }
            }
            fingers.iter().for_each(|key| desk.release(*key, order));
            assert!(desk.down.is_empty(), "left down: {:?}", desk.app);
            assert!(!owes(&desk.rules));
            // Nor a release the app saw no press of.
            for key in keys {
                let mut down = false;
                for (_, press) in desk.app.iter().filter(|(seen, _)| *seen == key) {
                    assert!(*press || down, "a lone release");
                    down = *press;
                }
            }
        }
    }

    #[test]
    fn the_windows_key_under_an_open_ring_leaves_win_and_a_number_to_the_bar() {
        // The ring's hook is the newer one, so it decides first; what it
        // passes reaches the Windows key's.
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        let mut bar = HookRules::default();
        let mut desk = Desk::default();
        let mut taken = Vec::new();
        for (key, down) in [(VK_LWIN, true), (THREE, true), (THREE, false), (VK_LWIN, false)] {
            let before = desk.app.len();
            // The ring still reads open: closing it takes the host a moment.
            desk.event(key, down, open());
            assert_eq!(desk.app.len(), before + 1, "the ring's hook passes {key:#x}");
            let key = HookKey {
                vk: key,
                down,
                ours: false,
                win_held: true,
                already_down: false,
                modifiers_down: WinChordMods::default(),
                time: 0,
            };
            if let HookDirective::TakeChord(chords) = bar.on_key(key, &config, HookGate { take: true }) {
                taken.extend(chords);
            }
        }
        assert_eq!(desk.said, [RingInput::OtherKey], "the ring closes and hears no number");
        assert_eq!(taken, [WinChord::Number(3, WinChordMods::default())]);
    }
}
