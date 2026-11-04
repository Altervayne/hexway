//! Where a global shortcut stands: unbound, held back by a gate, registered,
//! or refused, and why. Refusals are memory only: each sync records what it
//! could not register and forgets it on a later success, or once the chord is
//! no longer asked for (changed, removed, or held back by a gate). While the
//! startup tries are still running a refusal reads as pending.

// -- Crate Imports --
use super::entries::{ShortcutEntry, usage_of};
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::config::HotkeyChord;
use crate::platform::HotkeyError;

/// Why a bound chord is not registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Inactive {
    /// The tray's panel exists only while Hexway holds the tray.
    TrayNotHeld,
    /// The routine cannot run.
    NotUsable,
    /// Windows' own screen capture holds Print Screen.
    HeldByWindows,
}

/// Why a chord asked for could not be registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Refusal {
    TakenByAnotherApp,
    /// Another of Hexway's hotkeys registered it first.
    HeldBy(HotkeyHolder),
    /// Windows refused it for another reason, as it said.
    Os(String),
}

/// Where an entry stands.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "nothing shows a shortcut's status yet"))]
pub(in crate::app::state) enum ShortcutStatus {
    /// No chord is set, or the switch is off.
    Unbound,
    Inactive(Inactive),
    Active,
    /// Refused while the startup tries still run.
    Pending,
    Refused(Refusal),
}

/// Each chord refused at the last try, by the hotkey that asked for it.
#[derive(Debug, Default)]
pub(in crate::app::state) struct RefusalBook {
    refused: Vec<(HotkeyHolder, HotkeyChord, Refusal)>,
}

impl RefusalBook {
    /// `holder` could not register `chord`; an older refusal of it goes.
    pub(in crate::app::state) fn refuse(&mut self, holder: HotkeyHolder, chord: HotkeyChord, refusal: Refusal) {
        self.clear(&holder);
        self.refused.push((holder, chord, refusal));
    }

    /// `holder` registered, or asks for nothing.
    pub(in crate::app::state) fn clear(&mut self, holder: &HotkeyHolder) {
        self.refused.retain(|(refused, _, _)| refused != holder);
    }

    /// Forget each numbered hotkey's refusal of a chord no longer in
    /// `wanted`; Start's stays, as its own sync keeps it.
    pub(in crate::app::state) fn keep_wanted(&mut self, wanted: &[(HotkeyUse, HotkeyChord)]) {
        self.refused.retain(|(holder, chord, _)| match holder {
            HotkeyHolder::Start => true,
            HotkeyHolder::Numbered(usage) => wanted.iter().any(|(asked, wanted)| asked == usage && wanted == chord),
        });
    }

    /// Why `holder` could not register `chord`, if it could not.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing shows a shortcut's status yet"))]
    pub(in crate::app::state) fn refusal(&self, holder: &HotkeyHolder, chord: HotkeyChord) -> Option<&Refusal> {
        self.refused
            .iter()
            .find(|(refused, refused_chord, _)| refused == holder && *refused_chord == chord)
            .map(|(_, _, refusal)| refusal)
    }
}

/// Where `entry` stands, given the refusals; `quiet` while the startup tries
/// still run.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing shows a shortcut's status yet"))]
pub(in crate::app::state) fn status_of(entry: &ShortcutEntry, book: &RefusalBook, quiet: bool) -> ShortcutStatus {
    let Some(chord) = entry.live else {
        return match (entry.bound, entry.inactive) {
            (Some(_), Some(why)) => ShortcutStatus::Inactive(why),
            _ => ShortcutStatus::Unbound,
        };
    };
    let holder = usage_of(entry.target.clone()).map_or(HotkeyHolder::Start, HotkeyHolder::Numbered);
    match book.refusal(&holder, chord) {
        Some(_) if quiet => ShortcutStatus::Pending,
        Some(refusal) => ShortcutStatus::Refused(refusal.clone()),
        None => ShortcutStatus::Active,
    }
}

/// The refusal Windows' answer is.
pub(in crate::app::state) fn refusal_of(error: &HotkeyError) -> Refusal {
    match error {
        HotkeyError::TakenByAnotherApp => Refusal::TakenByAnotherApp,
        other => Refusal::Os(other.to_string()),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Inactive, Refusal, RefusalBook, ShortcutStatus, refusal_of, status_of};
    use crate::app::state::hive_state::HotkeyUse;
    use crate::app::state::hotkey_sync::HotkeyHolder;
    use crate::app::state::shortcut_registry::entries::ShortcutEntry;
    use crate::config::{HotkeyChord, HotkeyKey};
    use crate::platform::HotkeyError;
    use crate::ui::HotkeyTarget;

    fn chord(letter: u8) -> HotkeyChord {
        HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(letter) }
    }

    fn entry(target: HotkeyTarget, chord: Option<HotkeyChord>) -> ShortcutEntry {
        ShortcutEntry { target, bound: chord, live: chord, inactive: None }
    }

    #[test]
    fn a_refusal_reads_pending_while_the_startup_tries_run_and_one_refusal_per_hotkey_is_kept() {
        let mut book = RefusalBook::default();
        let work = HotkeyHolder::Numbered(HotkeyUse::Hive("work".to_owned()));
        book.refuse(work.clone(), chord(b'V'), Refusal::Os("old".to_owned()));
        book.refuse(work.clone(), chord(b'W'), Refusal::TakenByAnotherApp);
        assert!(book.refusal(&work, chord(b'V')).is_none(), "the newer refusal replaces the older");
        let entry = entry(HotkeyTarget::Hive("work".to_owned()), Some(chord(b'W')));
        assert_eq!(status_of(&entry, &book, true), ShortcutStatus::Pending);
        assert_eq!(status_of(&entry, &book, false), ShortcutStatus::Refused(Refusal::TakenByAnotherApp));
        book.clear(&work);
        assert_eq!(status_of(&entry, &book, false), ShortcutStatus::Active);
    }

    #[test]
    fn windows_other_refusals_keep_the_words_the_failure_line_says() {
        let error = HotkeyError::RegistrationFailed(0x5);
        assert_eq!(refusal_of(&error), Refusal::Os(error.to_string()));
        assert_eq!(refusal_of(&HotkeyError::TakenByAnotherApp), Refusal::TakenByAnotherApp);
    }

    #[test]
    fn a_bound_chord_a_gate_holds_back_is_inactive_and_an_unbound_one_is_not() {
        let book = RefusalBook::default();
        let tray = ShortcutEntry { live: None, inactive: Some(Inactive::TrayNotHeld), ..entry(HotkeyTarget::Tray, Some(chord(b'T'))) };
        assert_eq!(status_of(&tray, &book, false), ShortcutStatus::Inactive(Inactive::TrayNotHeld));
        let unbound = ShortcutEntry { inactive: Some(Inactive::NotUsable), ..entry(HotkeyTarget::Routine("r".to_owned()), None) };
        assert_eq!(status_of(&unbound, &book, false), ShortcutStatus::Unbound);
        let start = entry(HotkeyTarget::Start, Some(chord(b'S')));
        assert_eq!(status_of(&start, &book, false), ShortcutStatus::Active);
    }
}
