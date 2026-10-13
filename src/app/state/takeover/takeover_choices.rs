//! The takeover's keyboard choices: the two Windows key switches as the flow
//! offers them and the Keyboard page writes them, Reset all's clearing of
//! them, and the facts the pages show. While Hexway holds the taskbar a
//! switch writes `state.ini` at once (WK-15); in the flow it is a pending
//! choice, written on Keep.

// -- Crate Imports --
use super::super::AppState;
use crate::config::{ShellWinKeys, WinKeyOwner, save_shell_keys_off};
use crate::ui::WinKeySwitch;

/// The owner a switch's state names.
pub(super) fn owner_of(switch: WinKeySwitch) -> WinKeyOwner {
    if switch.is_on() {
        WinKeyOwner::Hexway
    } else {
        WinKeyOwner::Windows
    }
}

impl AppState {
    /// The Windows key switch took a new owner: written at once while held,
    /// else the flow's pending choice.
    pub(super) fn choose_win_key(&mut self, owner: WinKeyOwner) {
        if self.takeover.phase.holds() {
            let keys = ShellWinKeys {
                win_key: owner,
                shortcuts: self.effective_win_keys().shortcuts,
            };
            self.choose_win_keys(keys);
        } else {
            self.takeover.flow_win_keys.win_key = owner;
        }
    }

    /// The shortcuts switch took a new owner, as `choose_win_key`.
    pub(super) fn choose_shortcuts(&mut self, owner: WinKeyOwner) {
        if self.takeover.phase.holds() {
            let keys = ShellWinKeys {
                win_key: self.effective_win_keys().win_key,
                shortcuts: owner,
            };
            self.choose_win_keys(keys);
        } else {
            self.takeover.flow_win_keys.shortcuts = owner;
        }
    }

    /// Reset all also leaves the Windows key switches Windows' (their Undo
    /// restores settings.ini only, never these).
    pub(super) fn forget_win_keys(&mut self) {
        if self.screens.state.shell.win_keys == ShellWinKeys::default() {
            return;
        }
        if let Some(path) = self.screens.state_path.as_deref() {
            if let Err(error) = save_shell_keys_off(path) {
                eprintln!("hexway: the Windows key switches could not be reset: {error}");
            }
        }
        self.screens.state.shell.win_keys = ShellWinKeys::default();
        self.sync_win_key_hook();
    }

    /// A switch as the page shows it: the flow's pending choice while the
    /// flow is open, else the stored one, a lock naming its line.
    pub(super) fn win_key_switch(&self, win_key: bool) -> WinKeySwitch {
        let side = &self.takeover;
        let chosen = if side.flow_open && !side.phase.holds() {
            side.flow_win_keys
        } else {
            self.screens
                .state
                .shell
                .win_keys_here(side.installation.as_deref())
        };
        let owner = if win_key { chosen.win_key } else { chosen.shortcuts };
        let lock = if win_key {
            &self.settings.config_file.shell_lock.win_key
        } else {
            &self.settings.config_file.shell_lock.shortcuts
        };
        match lock {
            Some(line) => WinKeySwitch::Locked(line.text()),
            None if owner == WinKeyOwner::Hexway => WinKeySwitch::On,
            None => WinKeySwitch::Off,
        }
    }
}
