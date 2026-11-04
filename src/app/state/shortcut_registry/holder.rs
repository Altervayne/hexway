//! Who holds a chord, in one of two views. `Gate::Live` is registration's:
//! a chord a gate holds back is not asked for, so it stays free for the next
//! entry. `Gate::Bound` is assignment's: a chord its setting holds counts
//! whether or not it is registered, so recording it for another hotkey names
//! the holder. In both views the earlier entry in the table's order wins.

// -- Crate Imports --
use super::entries::{ShortcutEntry, ShortcutSources, entries, usage_of};
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::config::HotkeyChord;
use crate::ui::HotkeyTarget;

/// Which chord of an entry a lookup reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Gate {
    /// The chord registration asks for.
    Live,
    /// The chord the setting holds.
    Bound,
}

impl ShortcutEntry {
    /// The entry's chord in `gate`'s view.
    pub(in crate::app::state) fn chord(&self, gate: Gate) -> Option<HotkeyChord> {
        match gate {
            Gate::Live => self.live,
            Gate::Bound => self.bound,
        }
    }
}

/// The numbered hotkeys to register, in order: every entry but Start's whose
/// chord is live.
pub(in crate::app::state) fn registrable(sources: &ShortcutSources) -> Vec<(HotkeyUse, HotkeyChord)> {
    entries(sources)
        .into_iter()
        .filter_map(|entry| {
            let chord = entry.chord(Gate::Live)?;
            usage_of(entry.target).map(|usage| (usage, chord))
        })
        .collect()
}

/// The first entry holding `chord` in `gate`'s view.
pub(in crate::app::state) fn holder_of(sources: &ShortcutSources, chord: HotkeyChord, gate: Gate) -> Option<HotkeyTarget> {
    entries(sources)
        .into_iter()
        .find(|entry| entry.chord(gate) == Some(chord))
        .map(|entry| entry.target)
}

/// Which registration a chord refused before Windows is asked clashes with:
/// Start's, else the first of `held` with it. `held` is every numbered
/// hotkey registered so far, in registration order.
pub(in crate::app::state) fn clash_holder<'held>(
    chord: HotkeyChord,
    start: Option<HotkeyChord>,
    mut held: impl Iterator<Item = (&'held HotkeyUse, HotkeyChord)>,
) -> Option<HotkeyHolder> {
    if start == Some(chord) {
        return Some(HotkeyHolder::Start);
    }
    held.find(|(_, taken)| *taken == chord).map(|(usage, _)| HotkeyHolder::Numbered(usage.clone()))
}
