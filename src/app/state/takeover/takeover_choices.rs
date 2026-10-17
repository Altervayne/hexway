//! The takeover's keyboard choices: the two Windows key switches as both
//! pages write them, at once and in every phase, Reset all's clearing of
//! them, and the facts the pages show, a switch `state.ini` refused
//! included.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{KeyChoice, KeySwitch, key_switch};
use crate::config::{ShellWinKeys, WinKeyOwner, save_shell_keys_off, save_shell_win_keys};
use crate::ui::WinKeySwitch;

impl AppState {
    /// A Windows key switch took a new owner, written at once. A choice
    /// `state.ini` does not take is said, on stderr and on the page, and the
    /// switch keeps showing what holds.
    pub(super) fn choose_win_key(&mut self, switch: KeySwitch, owner: WinKeyOwner) {
        let mut choice = KeyChoice {
            stored: &mut self.screens.state.shell,
            installation: self.takeover.installation.as_deref(),
            state_path: self.screens.state_path.as_deref(),
            refused: &mut self.takeover.keys_refused,
        };
        match choice.choose(switch, owner, save_shell_win_keys) {
            Ok(()) => self.sync_win_key_hook(),
            Err(error) => eprintln!("hexway: the Windows key choice could not be saved: {error}"),
        }
    }

    /// The switches' keys as they hold now, before any `config.ini` lock.
    pub(in crate::app::state) fn chosen_win_keys(&self) -> ShellWinKeys {
        self.screens.state.shell.win_keys_here(self.takeover.installation.as_deref())
    }

    /// Whether `state.ini` can never take a switch on this PC: no place for
    /// it, or no installation to bind it to.
    pub(super) fn win_keys_unsaved(&self) -> bool {
        self.takeover.installation.is_none() || self.screens.state_path.is_none()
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

    /// A switch as the page shows it: the keys that hold now, a lock naming
    /// its line.
    pub(super) fn win_key_switch(&self, switch: KeySwitch) -> WinKeySwitch {
        let chosen = self.chosen_win_keys();
        let locks = &self.settings.config_file.shell_lock;
        let (owner, lock) = match switch {
            KeySwitch::WinKey => (chosen.win_key, &locks.win_key),
            KeySwitch::Shortcuts => (chosen.shortcuts, &locks.shortcuts),
        };
        key_switch(owner, lock.as_ref().map(|line| line.text()))
    }
}
