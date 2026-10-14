//! The two Windows key switches between the page and `state.ini`. While the
//! flow shows, and through the trial it leads to, the flow's pending choice
//! holds, so the trial tries on what Keep writes; beside the Windows taskbar
//! and once kept, the keys stored for this installation hold. While Hexway
//! holds the taskbar a switch writes at once (WK-15), and what Hexway holds
//! follows only what was written, so a switch never shows a choice
//! `state.ini` did not take.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::path::Path;

// -- Crate Imports --
use super::TakeoverPhase;
use crate::config::{ShellChoice, ShellWinKeys, WinKeyOwner};
use crate::ui::WinKeySwitch;

/// One of the two switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum KeySwitch {
    /// The Windows key alone.
    WinKey,
    /// The Win chords.
    Shortcuts,
}

/// The owner a switch the page asks for names.
pub(in crate::app) fn owner_of(switch: &WinKeySwitch) -> WinKeyOwner {
    if switch.is_on() {
        WinKeyOwner::Hexway
    } else {
        WinKeyOwner::Windows
    }
}

/// Why a switch's choice was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum KeysNotWritten {
    /// `state.ini` has no place on this PC.
    NoStateFile,
    /// This Windows installation cannot be told, so nothing binds the keys
    /// to it.
    NoInstallation,
    /// The save refused, saying why.
    Refused(String),
}

impl Display for KeysNotWritten {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            KeysNotWritten::NoStateFile => write!(formatter, "state.ini has no place on this PC"),
            KeysNotWritten::NoInstallation => write!(formatter, "this Windows installation cannot be told"),
            KeysNotWritten::Refused(error) => write!(formatter, "{error}"),
        }
    }
}

/// The switches' state, borrowed from the app.
pub(in crate::app) struct KeyChoice<'a> {
    pub(in crate::app) phase: TakeoverPhase,
    pub(in crate::app) flow_open: bool,
    /// The flow's pending choice, written on Keep.
    pub(in crate::app) pending: &'a mut ShellWinKeys,
    /// `state.ini`'s `[shell]` as Hexway holds it.
    pub(in crate::app) stored: &'a mut ShellChoice,
    pub(in crate::app) installation: Option<&'a str>,
    pub(in crate::app) state_path: Option<&'a Path>,
}

impl KeyChoice<'_> {
    /// Turn `switch` to `owner`, the other switch as it holds now: the
    /// pending choice in the flow; written through `save` at once while
    /// Hexway holds the taskbar, the pending choice following so Keep writes
    /// the same. Nothing changes when it cannot be written.
    pub(in crate::app) fn choose(
        &mut self,
        switch: KeySwitch,
        owner: WinKeyOwner,
        save: impl FnOnce(&Path, &str, &ShellWinKeys) -> Result<(), String>,
    ) -> Result<(), KeysNotWritten> {
        let mut keys = chosen_keys(self.phase, self.flow_open, *self.pending, self.stored, self.installation);
        match switch {
            KeySwitch::WinKey => keys.win_key = owner,
            KeySwitch::Shortcuts => keys.shortcuts = owner,
        }
        if self.phase.holds() {
            let path = self.state_path.ok_or(KeysNotWritten::NoStateFile)?;
            let installation = self.installation.ok_or(KeysNotWritten::NoInstallation)?;
            save(path, installation, &keys).map_err(KeysNotWritten::Refused)?;
            self.stored.note_win_keys(installation, keys);
        }
        *self.pending = keys;
        Ok(())
    }
}

/// The keys that hold now: the flow's pending choice while the flow shows or
/// the trial runs, else the keys stored for `installation`.
pub(in crate::app) fn chosen_keys(
    phase: TakeoverPhase,
    flow_open: bool,
    pending: ShellWinKeys,
    stored: &ShellChoice,
    installation: Option<&str>,
) -> ShellWinKeys {
    if matches!(phase, TakeoverPhase::Trial { .. }) || (flow_open && !phase.holds()) {
        pending
    } else {
        stored.win_keys_here(installation)
    }
}

/// A switch as the page shows it: owned by `owner`, unless `config.ini`'s
/// line `lock` locks it off.
pub(in crate::app) fn key_switch(owner: WinKeyOwner, lock: Option<String>) -> WinKeySwitch {
    match lock {
        Some(line) => WinKeySwitch::Locked(line),
        None if owner == WinKeyOwner::Hexway => WinKeySwitch::On,
        None => WinKeySwitch::Off,
    }
}
