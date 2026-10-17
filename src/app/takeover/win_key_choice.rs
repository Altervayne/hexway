//! The two Windows key switches between the pages and `state.ini`. One write
//! path in every phase: a switch writes the keys for this installation at
//! once, beside the Windows taskbar, in the flow, through the trial and once
//! kept, so Not now or Bring it back never lose a choice, and Keep writes
//! the keys already stored. What Hexway holds follows only what was
//! written, so a switch never shows a choice `state.ini` did not take. The
//! hook still arms only while Hexway holds the taskbar.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::path::Path;

// -- Crate Imports --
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
    /// `state.ini`'s `[shell]` as Hexway holds it.
    pub(in crate::app) stored: &'a mut ShellChoice,
    pub(in crate::app) installation: Option<&'a str>,
    pub(in crate::app) state_path: Option<&'a Path>,
    /// The switch whose last write the save refused, said on its row until a
    /// write lands.
    pub(in crate::app) refused: &'a mut Option<KeySwitch>,
}

impl KeyChoice<'_> {
    /// Turn `switch` to `owner`, the other switch as it holds now, written
    /// through `save` at once. Nothing changes when it cannot be written.
    pub(in crate::app) fn choose(
        &mut self,
        switch: KeySwitch,
        owner: WinKeyOwner,
        save: impl FnOnce(&Path, &str, &ShellWinKeys) -> Result<(), String>,
    ) -> Result<(), KeysNotWritten> {
        let mut keys = self.stored.win_keys_here(self.installation);
        match switch {
            KeySwitch::WinKey => keys.win_key = owner,
            KeySwitch::Shortcuts => keys.shortcuts = owner,
        }
        let path = self.state_path.ok_or(KeysNotWritten::NoStateFile)?;
        let installation = self.installation.ok_or(KeysNotWritten::NoInstallation)?;
        if let Err(error) = save(path, installation, &keys) {
            *self.refused = Some(switch);
            return Err(KeysNotWritten::Refused(error));
        }
        *self.refused = None;
        self.stored.note_win_keys(installation, keys);
        Ok(())
    }
}

/// Keep the trial: write the takeover as kept on `installation` and the
/// Windows build `build`, with the switches exactly as `stored` holds them,
/// through `save`; what Hexway holds follows only a write that landed.
pub(in crate::app) fn keep_keys(
    stored: &mut ShellChoice,
    (installation, build): (Option<&str>, Option<u32>),
    state_path: Option<&Path>,
    save: impl FnOnce(&Path, &str, Option<u32>, &ShellWinKeys) -> Result<(), String>,
) -> Result<(), KeysNotWritten> {
    let keys = stored.win_keys_here(installation);
    let path = state_path.ok_or(KeysNotWritten::NoStateFile)?;
    let installation = installation.ok_or(KeysNotWritten::NoInstallation)?;
    save(path, installation, build, &keys).map_err(KeysNotWritten::Refused)?;
    stored.note_kept(installation, build, keys);
    Ok(())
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
