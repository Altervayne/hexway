//! The hotkeys' sync on a host with no window: Windows' answers are injected,
//! so each refusal the sync records, and each one it clears, is seen.

// -- Crate Imports --
use super::status::{Refusal, RefusalBook, ShortcutStatus, status_of};
use super::entries::ShortcutEntry;
use super::sync::{HeldHotkey, NumberedHost, RefusalHost, StartHost, sync_numbered, sync_start};
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting};
use crate::platform::HotkeyError;
use crate::ui::HotkeyTarget;

/// What Windows answers a second registration under one id.
const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;

/// A numbered hotkey the fake host holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Registered {
    pub(super) usage: HotkeyUse,
    pub(super) chord: HotkeyChord,
    pub(super) number: u16,
}

impl HeldHotkey for Registered {
    fn usage(&self) -> &HotkeyUse {
        &self.usage
    }

    fn chord(&self) -> HotkeyChord {
        self.chord
    }

    fn number(&self) -> u16 {
        self.number
    }
}

/// A host whose Windows refuses the chords in `other_apps` and grants the
/// rest.
#[derive(Debug, Default)]
pub(super) struct FakeHost {
    pub(super) held: Vec<Registered>,
    pub(super) start: Option<HotkeyChord>,
    pub(super) refusals: RefusalBook,
    pub(super) other_apps: Vec<HotkeyChord>,
    /// Each failure said, as `usage chord reason`.
    pub(super) said: Vec<String>,
    pub(super) asked: usize,
}

impl FakeHost {
    fn windows(&mut self, chord: HotkeyChord) -> Result<(), HotkeyError> {
        self.asked += 1;
        if self.other_apps.contains(&chord) { Err(HotkeyError::TakenByAnotherApp) } else { Ok(()) }
    }
}

impl RefusalHost for FakeHost {
    fn refusals(&mut self) -> &mut RefusalBook {
        &mut self.refusals
    }
}

impl NumberedHost for FakeHost {
    type Held = Registered;

    fn held(&self) -> &[Registered] {
        &self.held
    }

    fn held_mut(&mut self) -> &mut Vec<Registered> {
        &mut self.held
    }

    fn owner(&self, usage: &HotkeyUse) -> String {
        format!("{usage:?}")
    }

    fn register(&mut self, number: u16, usage: HotkeyUse, chord: HotkeyChord) -> Result<(), HotkeyError> {
        self.windows(chord)?;
        self.held.push(Registered { usage, chord, number });
        Ok(())
    }

    fn say_refused(&mut self, usage: &HotkeyUse, chord: HotkeyChord, reason: &str) {
        self.said.push(format!("{usage:?} {chord} {reason}"));
    }
}

impl StartHost for FakeHost {
    fn start_chord(&self) -> Option<HotkeyChord> {
        self.start
    }

    fn release_start(&mut self) {
        self.start = None;
    }

    fn register_start(&mut self, chord: HotkeyChord) -> Result<(), HotkeyError> {
        // Windows keeps one registration per id: a second one is refused
        // until the first is let go.
        if self.start.is_some() {
            return Err(HotkeyError::RegistrationFailed(ERROR_HOTKEY_ALREADY_REGISTERED));
        }
        self.windows(chord)?;
        self.start = Some(chord);
        Ok(())
    }

    fn start_registered(&mut self) {}

    fn say_start_refused(&mut self, chord: HotkeyChord, error: &HotkeyError) {
        self.said.push(format!("Start {chord} {error}"));
    }
}

fn chord(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(letter) }
}

fn hive(id: &str) -> HotkeyUse {
    HotkeyUse::Hive(id.to_owned())
}

fn refusal(host: &FakeHost, usage: HotkeyUse, chord: HotkeyChord) -> Option<&Refusal> {
    host.refusals.refusal(&HotkeyHolder::Numbered(usage), chord)
}

#[test]
fn a_chord_another_app_holds_is_refused_and_a_later_success_clears_it() {
    let mut host = FakeHost { other_apps: vec![chord(b'W')], ..FakeHost::default() };
    let wanted = vec![(hive("work"), chord(b'W'))];
    sync_numbered(&mut host, wanted.clone(), None);
    assert_eq!(refusal(&host, hive("work"), chord(b'W')), Some(&Refusal::TakenByAnotherApp));
    assert_eq!(host.said, [format!("{:?} {} another app already uses it", hive("work"), chord(b'W'))]);
    let entry = ShortcutEntry { target: HotkeyTarget::Hive("work".to_owned()), bound: Some(chord(b'W')), live: Some(chord(b'W')), inactive: None };
    assert_eq!(status_of(&entry, &host.refusals, true), ShortcutStatus::Pending);
    host.other_apps.clear();
    sync_numbered(&mut host, wanted, None);
    assert_eq!(refusal(&host, hive("work"), chord(b'W')), None, "registered, so no longer refused");
    assert_eq!(status_of(&entry, &host.refusals, false), ShortcutStatus::Active);
}

#[test]
fn a_refusal_goes_when_its_chord_is_changed_or_no_longer_asked_for() {
    let mut host = FakeHost { other_apps: vec![chord(b'W'), chord(b'T')], ..FakeHost::default() };
    sync_numbered(&mut host, vec![(hive("work"), chord(b'W')), (HotkeyUse::Tray, chord(b'T'))], None);
    assert!(refusal(&host, HotkeyUse::Tray, chord(b'T')).is_some());
    sync_numbered(&mut host, vec![(hive("work"), chord(b'W'))], None);
    assert!(refusal(&host, HotkeyUse::Tray, chord(b'T')).is_none(), "the tray is no longer held, or its chord went");
    assert!(refusal(&host, hive("work"), chord(b'W')).is_some(), "still asked for, still refused");
    sync_numbered(&mut host, vec![(hive("work"), chord(b'V'))], None);
    assert!(refusal(&host, hive("work"), chord(b'W')).is_none(), "rebound");
    assert_eq!(host.held, [Registered { usage: hive("work"), chord: chord(b'V'), number: 0 }]);
}

#[test]
fn a_duplicate_is_refused_as_held_by_the_first_and_starts_chord_by_start() {
    let mut host = FakeHost::default();
    let wanted = vec![(hive("work"), chord(b'W')), (hive("music"), chord(b'W')), (HotkeyUse::Quiet, chord(b'S'))];
    sync_numbered(&mut host, wanted, Some(chord(b'S')));
    assert_eq!(host.held, [Registered { usage: hive("work"), chord: chord(b'W'), number: 0 }]);
    let first = HotkeyHolder::Numbered(hive("work"));
    assert_eq!(refusal(&host, hive("music"), chord(b'W')), Some(&Refusal::HeldBy(first)));
    assert_eq!(refusal(&host, HotkeyUse::Quiet, chord(b'S')), Some(&Refusal::HeldBy(HotkeyHolder::Start)));
    assert_eq!(host.asked, 1, "a clash is settled before Windows is asked");
}

#[test]
fn a_hotkey_held_already_stays_and_numbers_are_reused() {
    let mut host = FakeHost::default();
    sync_numbered(&mut host, vec![(hive("work"), chord(b'W')), (HotkeyUse::Measure, chord(b'M'))], None);
    sync_numbered(&mut host, vec![(HotkeyUse::Pick, chord(b'P')), (hive("work"), chord(b'W'))], None);
    assert_eq!(host.asked, 3, "work is not asked for again");
    let numbers: Vec<(HotkeyUse, u16)> = host.held.iter().map(|held| (held.usage.clone(), held.number)).collect();
    assert_eq!(numbers, [(hive("work"), 0), (HotkeyUse::Pick, 1)]);
}

#[test]
fn starts_refusal_is_kept_until_it_registers_is_turned_off_or_set_back() {
    let mut host = FakeHost { start: Some(chord(b'A')), other_apps: vec![chord(b'B')], ..FakeHost::default() };
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), None);
    assert_eq!(host.refusals.refusal(&HotkeyHolder::Start, chord(b'B')), Some(&Refusal::TakenByAnotherApp));
    assert_eq!(host.start, Some(chord(b'A')), "the chord held before stays");
    sync_start(&mut host, HotkeySetting::Chord(chord(b'A')), None);
    assert_eq!(host.refusals.refusal(&HotkeyHolder::Start, chord(b'B')), None, "set back to the chord it holds");
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), None);
    sync_start(&mut host, HotkeySetting::Off, None);
    assert_eq!((host.start, host.refusals.refusal(&HotkeyHolder::Start, chord(b'B'))), (None, None), "turned off");
    host.start = Some(chord(b'A'));
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), None);
    host.other_apps.clear();
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), None);
    assert_eq!((host.start, host.refusals.refusal(&HotkeyHolder::Start, chord(b'B'))), (Some(chord(b'B')), None));
}

#[test]
fn a_new_start_chord_replaces_the_one_held_once_that_one_is_let_go() {
    let mut host = FakeHost { start: Some(chord(b'A')), ..FakeHost::default() };
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), None);
    assert_eq!(host.start, Some(chord(b'B')));
    assert_eq!(host.refusals.refusal(&HotkeyHolder::Start, chord(b'B')), None);
    assert!(host.said.is_empty(), "nothing failed");
}

#[test]
fn a_refused_start_chord_falls_back_to_the_one_just_let_go_and_says_it() {
    let mut host = FakeHost { other_apps: vec![chord(b'B')], ..FakeHost::default() };
    sync_start(&mut host, HotkeySetting::Chord(chord(b'B')), Some(chord(b'A')));
    assert_eq!(host.start, Some(chord(b'A')));
    assert_eq!(host.said, [format!("Start {} another app already uses it", chord(b'B'))]);
}
