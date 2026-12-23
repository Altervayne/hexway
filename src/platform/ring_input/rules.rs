//! What the keyboard hook takes from the app in front, as a pure state
//! machine over the events it sees, tested without Windows. A press is
//! swallowed with its repeats and its release, or passed with them, never
//! half of each, whatever the ring does in between. Hexway's own injected
//! input is ignored; an on-screen keyboard's counts like a real one. While the
//! UI is stalled nothing new is taken.

// -- Crate Imports --
use super::{RingInput, RingKey};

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

/// The shortcut that opened the ring: its main key, and which of Ctrl, Alt
/// and Shift it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shortcut {
    /// Never 0.
    pub(super) key: u8,
    pub(super) control: bool,
    pub(super) alt: bool,
    pub(super) shift: bool,
}

/// What the keyboard hook works for, packed in one word it reads per event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct RingOrder {
    /// Counts the rings opened, so a new one starts afresh.
    pub(super) ring: u16,
    /// A ring is open. Closed, the hook only sees a held key through.
    pub(super) open: bool,
    /// `None` for a ring the side button opened.
    pub(super) shortcut: Option<Shortcut>,
}

impl RingOrder {
    pub(super) fn pack(self) -> u32 {
        let shortcut = self.shortcut.map_or(0, |shortcut| {
            u32::from(shortcut.key)
                | u32::from(shortcut.control) << 8
                | u32::from(shortcut.alt) << 9
                | u32::from(shortcut.shift) << 10
        });
        shortcut | u32::from(self.open) << 11 | u32::from(self.ring) << 16
    }

    pub(super) fn unpack(word: u32) -> RingOrder {
        let bit = |place: u32| word >> place & 1 == 1;
        let key = word as u8;
        RingOrder {
            ring: (word >> 16) as u16,
            open: bit(11),
            shortcut: (key != 0).then(|| Shortcut { key, control: bit(8), alt: bit(9), shift: bit(10) }),
        }
    }
}

/// One key event. `ours` marks Hexway's own injected keys; `stalled` that the
/// UI has not taken what was heard for too long.
#[derive(Clone, Copy, Debug)]
pub(super) struct KeyEvent {
    pub(super) key: u32,
    pub(super) down: bool,
    pub(super) ours: bool,
    pub(super) stalled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct KeyRules {
    ring: u16,
    /// The ring keys swallowed and not yet released, a bit each.
    held: u32,
    /// The shortcut's main key came up since the ring opened.
    released: bool,
    /// A key reached the app, so the ring is closing: nothing more is taken.
    leaving: bool,
}

impl KeyRules {
    /// Decide one event. `is_down` is Windows' own state of a key before this
    /// event; it is asked only for a fresh press while a ring is open.
    pub(super) fn on_key(&mut self, event: KeyEvent, order: RingOrder, mut is_down: impl FnMut(u32) -> bool) -> Directive {
        if event.ours {
            return PASS;
        }
        self.follow(order);
        let taken = ring_key(event.key);
        let bit = taken.map_or(0, |(_, bit)| bit);
        if !event.down {
            return self.on_release(event.key, bit, order);
        }
        let stalled = event.stalled && order.open;
        if self.held & bit != 0 {
            if !stalled {
                return SWALLOW;
            }
            // From here the app gets this press whole: a repeat, then its release.
            self.held &= !bit;
            return self.pass_and_leave();
        }
        if !order.open || self.leaving || is_modifier(event.key) {
            return PASS;
        }
        if let Some(shortcut) = order.shortcut.filter(|shortcut| u32::from(shortcut.key) == event.key) {
            // The shortcut pressed again reaches the host as its hotkey.
            if !self.released || matches_modifiers(shortcut, &mut is_down) {
                return PASS;
            }
        }
        // A key the app already has down, from before the ring: its repeats
        // and its release stay the app's.
        if is_down(event.key) {
            return PASS;
        }
        match taken {
            Some((key, bit)) if !stalled => {
                self.held |= bit;
                Directive { swallow: true, say: Some(RingInput::Key(key)) }
            }
            _ => self.pass_and_leave(),
        }
    }

    fn on_release(&mut self, key: u32, bit: u32, order: RingOrder) -> Directive {
        let swallow = self.held & bit != 0;
        self.held &= !bit;
        let say = order
            .shortcut
            .filter(|shortcut| u32::from(shortcut.key) == key)
            .and_then(|_| self.release_shortcut(order));
        Directive { swallow, say }
    }

    /// Note that the shortcut's main key is up. Said once per ring.
    pub(super) fn release_shortcut(&mut self, order: RingOrder) -> Option<RingInput> {
        self.follow(order);
        let first = order.open && order.shortcut.is_some() && !self.released;
        self.released |= first;
        first.then_some(RingInput::ShortcutReleased)
    }

    /// The main key whose release is still awaited.
    pub(super) fn awaited(&mut self, order: RingOrder) -> Option<u32> {
        self.follow(order);
        order.shortcut.filter(|_| order.open && !self.released).map(|shortcut| u32::from(shortcut.key))
    }

    /// Whether a swallowed press still waits for its release.
    pub(super) fn holds(&self) -> bool {
        self.held != 0
    }

    /// Forget the held keys: Windows had removed the hook, so their releases
    /// may have gone by.
    pub(super) fn forget(&mut self) {
        self.held = 0;
    }

    fn follow(&mut self, order: RingOrder) {
        if self.ring != order.ring {
            *self = KeyRules { ring: order.ring, held: self.held, ..KeyRules::default() };
        }
    }

    fn pass_and_leave(&mut self) -> Directive {
        let say = (!self.leaving).then_some(RingInput::OtherKey);
        self.leaving = true;
        Directive { swallow: false, say }
    }
}

/// The ring key a virtual key is, and its bit among the held ones. A digit's
/// two keys are two bits, as both can be down.
fn ring_key(key: u32) -> Option<(RingKey, u32)> {
    let place = |index: u32| 1u32 << index;
    Some(match key {
        0x08 => (RingKey::Backspace, place(0)),
        0x0D => (RingKey::Enter, place(1)),
        0x1B => (RingKey::Escape, place(2)),
        0x25 => (RingKey::Left, place(3)),
        0x26 => (RingKey::Up, place(4)),
        0x27 => (RingKey::Right, place(5)),
        0x28 => (RingKey::Down, place(6)),
        0x31..=0x38 => (RingKey::Digit((key - 0x30) as u8), place(key - 0x31 + 7)),
        0x61..=0x68 => (RingKey::Digit((key - 0x60) as u8), place(key - 0x61 + 15)),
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
        KeyEvent, KeyRules, RingOrder, Shortcut, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, ring_key,
    };
    use crate::platform::ring_input::{RingInput, RingKey};
    use crate::platform::win_key::{HookDirective, HookGate, HookKey, HookRules, WinChord, WinChordMods, WinKeyConfig};

    const Q: u32 = 0x51;
    const ENTER: u32 = 0x0D;
    const ESCAPE: u32 = 0x1B;
    const DOWN_ARROW: u32 = 0x28;
    const THREE: u32 = 0x33;
    const LETTER: u32 = 0x48;

    /// Every virtual key.
    const EVERY_KEY: std::ops::RangeInclusive<u32> = 1..=0xFE;

    /// Ctrl+Alt+Q.
    fn shortcut() -> Shortcut {
        Shortcut { key: Q as u8, control: true, alt: true, shift: false }
    }

    fn open() -> RingOrder {
        RingOrder { ring: 1, open: true, shortcut: Some(shortcut()) }
    }

    fn closed() -> RingOrder {
        RingOrder { open: false, ..open() }
    }

    /// The hook's rules over a keyboard and an app in front: what the app and
    /// Windows' own key state saw is what the hook passed.
    #[derive(Default)]
    struct Desk {
        rules: KeyRules,
        /// The keys Windows reports down.
        down: Vec<u32>,
        stalled: bool,
        /// What reached the app: the key, and whether it was a press.
        app: Vec<(u32, bool)>,
        said: Vec<RingInput>,
    }

    impl Desk {
        /// A desk with `down` held from before the ring.
        fn with_down(down: &[u32]) -> Desk {
            Desk { down: down.to_vec(), ..Desk::default() }
        }

        fn event(&mut self, key: u32, down: bool, order: RingOrder) {
            let event = KeyEvent { key, down, ours: false, stalled: self.stalled };
            let held = self.down.clone();
            let directive = self.rules.on_key(event, order, |key| held.contains(&key));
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

        fn tap(&mut self, key: u32, order: RingOrder) {
            self.press(key, order);
            self.release(key, order);
        }
    }

    #[test]
    fn an_order_survives_its_word() {
        let mods = [false, true];
        for (control, alt, shift) in mods.into_iter().flat_map(|c| mods.into_iter().flat_map(move |a| mods.map(|s| (c, a, s)))) {
            for ring in [0, 1, u16::MAX] {
                let order = RingOrder { ring, open: control, shortcut: Some(Shortcut { key: 0x87, control, alt, shift }) };
                assert_eq!(RingOrder::unpack(order.pack()), order);
                let bare = RingOrder { shortcut: None, ..order };
                assert_eq!(RingOrder::unpack(bare.pack()), bare);
            }
        }
        assert_eq!(RingOrder::unpack(0), RingOrder::default(), "at first no ring is open");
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
            let mut desk = Desk::default();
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
    fn every_ring_key_has_a_bit_of_its_own_and_no_other_key_has_one() {
        let mut seen = 0u32;
        for (key, (_, bit)) in EVERY_KEY.filter_map(|key| Some((key, ring_key(key)?))) {
            assert_eq!(bit.count_ones(), 1);
            assert_eq!(seen & bit, 0, "{key:#x}");
            seen |= bit;
        }
        assert_eq!(seen.count_ones(), 7 + 8 + 8);
        for key in [0x30, 0x39, 0x60, 0x69, LETTER, 0x20, 0x09] {
            assert_eq!(ring_key(key), None, "{key:#x}");
        }
    }

    #[test]
    fn every_other_key_reaches_the_app_whole_and_only_a_modifier_leaves_the_ring_open() {
        let modifiers = [VK_SHIFT, VK_CONTROL, VK_MENU, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];
        for key in EVERY_KEY.filter(|key| ring_key(*key).is_none()) {
            // The ring a side button opened has no shortcut.
            let order = RingOrder { shortcut: None, ..open() };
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
            // The held main key repeats: neither another key nor a new press.
            desk.press(Q, open());
            order_of_release.into_iter().for_each(|key| desk.release(key, open()));
            assert_eq!(desk.said, [RingInput::ShortcutReleased]);
            assert!(desk.down.is_empty(), "every release reached Windows");
        }
    }

    #[test]
    fn a_release_found_by_the_look_is_not_said_again_by_the_key() {
        let mut desk = Desk::default();
        assert_eq!(desk.rules.awaited(open()), Some(Q));
        assert_eq!(desk.rules.release_shortcut(open()), Some(RingInput::ShortcutReleased));
        assert_eq!(desk.rules.awaited(open()), None);
        assert_eq!(desk.rules.release_shortcut(open()), None);
        desk.release(Q, open());
        assert!(desk.said.is_empty());
        let no_shortcut = RingOrder { ring: 2, shortcut: None, ..open() };
        assert_eq!((desk.rules.awaited(no_shortcut), desk.rules.release_shortcut(no_shortcut)), (None, None));
        assert_eq!(desk.rules.awaited(RingOrder { ring: 3, ..closed() }), None, "a closed ring awaits nothing");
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
    fn a_shortcut_on_a_ring_key_passes_while_held_and_is_a_ring_key_after() {
        let order = RingOrder { shortcut: Some(Shortcut { key: THREE as u8, ..shortcut() }), ..open() };
        let mut desk = Desk::with_down(&[VK_CONTROL, VK_MENU, THREE]);
        desk.press(THREE, order);
        desk.release(THREE, order);
        assert_eq!(desk.said, [RingInput::ShortcutReleased]);
        assert_eq!(desk.app, [(THREE, true), (THREE, false)]);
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
        assert!(!desk.rules.holds());
    }

    #[test]
    fn a_ring_opened_while_the_last_one_s_key_is_held_does_not_pick_with_it() {
        let mut desk = Desk::default();
        desk.press(THREE, open());
        let next = RingOrder { ring: 2, ..open() };
        desk.press(THREE, next);
        desk.release(THREE, next);
        assert_eq!(desk.said, [RingInput::Key(RingKey::Digit(3))], "the first ring's");
        desk.tap(THREE, next);
        assert_eq!(desk.said.len(), 2, "a fresh press picks");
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
            let event = KeyEvent { key, down, ours: true, stalled: false };
            let directive = rules.on_key(event, open(), |_| unreachable!("no state is asked"));
            assert!(!directive.swallow && directive.say.is_none());
        }
        assert!(!rules.holds());
        assert_eq!(rules.awaited(open()), Some(Q));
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
            assert!(!desk.rules.holds());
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
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, exclusions: Vec::new() };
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
            };
            if let HookDirective::TakeChord(chords) = bar.on_key(key, &config, HookGate { take: true }) {
                taken.extend(chords);
            }
        }
        assert_eq!(desk.said, [RingInput::OtherKey], "the ring closes and hears no number");
        assert_eq!(taken, [WinChord::Number(3, WinChordMods::default())]);
    }
}
