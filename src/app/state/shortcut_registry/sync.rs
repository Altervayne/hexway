//! The hotkeys' sync, apart from the state it runs on: the numbered
//! hotkeys' pass and Start's, each over a host that holds the registrations,
//! asks Windows and says a failure. Each pass also keeps the refusals: what
//! could not register is recorded, a success clears it, and a chord no
//! longer asked for drops its refusal.

// -- Crate Imports --
use super::holder::clash_holder;
use super::status::{Refusal, RefusalBook, refusal_of};
use crate::app::state::hive_hotkeys::{clash_of, free_number};
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::app::state::start_hotkey::kept_on_failure;
use crate::config::{HotkeyChord, HotkeySetting};
use crate::platform::HotkeyError;

/// A numbered hotkey registered on the host.
pub(in crate::app::state) trait HeldHotkey {
    fn usage(&self) -> &HotkeyUse;
    fn chord(&self) -> HotkeyChord;
    fn number(&self) -> u16;
}

/// Where the hotkeys' refusals are kept.
pub(in crate::app::state) trait RefusalHost {
    fn refusals(&mut self) -> &mut RefusalBook;
}

/// What the numbered hotkeys' sync runs on.
pub(in crate::app::state) trait NumberedHost: RefusalHost {
    type Held: HeldHotkey;
    fn held(&self) -> &[Self::Held];
    fn held_mut(&mut self) -> &mut Vec<Self::Held>;
    /// What a hotkey is for, as its refusal names it.
    fn owner(&self, usage: &HotkeyUse) -> String;
    /// Ask Windows for `chord` under `number`, holding it on success.
    fn register(&mut self, number: u16, usage: HotkeyUse, chord: HotkeyChord) -> Result<(), HotkeyError>;
    /// Say once that `chord` could not be registered for `usage`, and why.
    fn say_refused(&mut self, usage: &HotkeyUse, chord: HotkeyChord, reason: &str);
}

/// What Start's sync runs on.
pub(in crate::app::state) trait StartHost: RefusalHost {
    /// The chord Start's registration holds.
    fn start_chord(&self) -> Option<HotkeyChord>;
    fn release_start(&mut self);
    /// Ask Windows for `chord`, holding it on success.
    fn register_start(&mut self, chord: HotkeyChord) -> Result<(), HotkeyError>;
    /// Start's chord registered: a failure is said again if it recurs.
    fn start_registered(&mut self);
    /// Say once that `chord` could not be registered, and why.
    fn say_start_refused(&mut self, chord: HotkeyChord, error: &HotkeyError);
}

/// Register the numbered hotkeys in `wanted`, in order; one held already
/// stays. A chord Start (`start`) or an earlier hotkey holds is refused
/// before Windows is asked.
pub(in crate::app::state) fn sync_numbered(
    host: &mut impl NumberedHost,
    wanted: Vec<(HotkeyUse, HotkeyChord)>,
    start: Option<HotkeyChord>,
) {
    host.refusals().keep_wanted(&wanted);
    host.held_mut().retain(|held| {
        wanted
            .iter()
            .any(|(usage, chord)| usage == held.usage() && *chord == held.chord())
    });
    let mut taken: Vec<(String, HotkeyChord)> =
        host.held().iter().map(|hotkey| (host.owner(hotkey.usage()), hotkey.chord())).collect();
    for (usage, chord) in wanted {
        let held = host.held().iter().any(|hotkey| *hotkey.usage() == usage && hotkey.chord() == chord);
        if held {
            continue;
        }
        if let Some(reason) = clash_of(chord, start, &taken) {
            let registered = host.held().iter().map(|hotkey| (hotkey.usage(), hotkey.chord()));
            let refusal = clash_holder(chord, start, registered).map_or_else(|| Refusal::Os(reason.clone()), Refusal::HeldBy);
            refuse(host, &usage, chord, &reason, refusal);
            continue;
        }
        let number = free_number(host.held().iter().map(HeldHotkey::number));
        match host.register(number, usage.clone(), chord) {
            Ok(()) => {
                host.refusals().clear(&HotkeyHolder::Numbered(usage.clone()));
                taken.push((host.owner(&usage), chord));
            }
            Err(error) => refuse(host, &usage, chord, &reason_of(&error), refusal_of(&error)),
        }
    }
}

/// Register the chord `setting` asks for, if it is not the one held. When
/// it cannot be registered, the chord held before stays: the one still held,
/// else `released`, let go just before.
pub(in crate::app::state) fn sync_start(host: &mut impl StartHost, setting: HotkeySetting, released: Option<HotkeyChord>) {
    let wanted = match setting {
        HotkeySetting::Off => {
            host.release_start();
            host.refusals().clear(&HotkeyHolder::Start);
            return;
        }
        HotkeySetting::Chord(chord) => chord,
    };
    if host.start_chord() == Some(wanted) {
        host.refusals().clear(&HotkeyHolder::Start);
        return;
    }
    let previous = kept_on_failure(host.start_chord(), released);
    // A process holds one registration per id: the old one goes first.
    host.release_start();
    match host.register_start(wanted) {
        Ok(()) => {
            host.start_registered();
            host.refusals().clear(&HotkeyHolder::Start);
        }
        Err(error) => {
            host.refusals().refuse(HotkeyHolder::Start, wanted, refusal_of(&error));
            host.say_start_refused(wanted, &error);
            if let Some(chord) = previous {
                let _ = host.register_start(chord);
            }
        }
    }
}

/// Keep that `chord` could not be registered for `usage`, and say it.
fn refuse(host: &mut impl NumberedHost, usage: &HotkeyUse, chord: HotkeyChord, reason: &str, refusal: Refusal) {
    host.refusals().refuse(HotkeyHolder::Numbered(usage.clone()), chord, refusal);
    host.say_refused(usage, chord, reason);
}

/// Why Windows refused a chord.
fn reason_of(error: &HotkeyError) -> String {
    match error {
        HotkeyError::TakenByAnotherApp => "another app already uses it".to_owned(),
        other => other.to_string(),
    }
}
