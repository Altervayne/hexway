//! The takeover's keyboard choices: the two Windows key switches as the flow
//! offers them and the Keyboard page writes them, Reset all's clearing of
//! them, and the facts the pages show. While Hexway holds the taskbar a
//! switch writes `state.ini` at once (WK-15); in the flow it is a pending
//! choice, written on Keep, and the trial tries it on.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{KeyChoice, KeySwitch, chosen_keys, key_switch};
use crate::config::{ShellWinKeys, WinKeyOwner, save_shell_keys_off, save_shell_win_keys};
use crate::ui::WinKeySwitch;

impl AppState {
    /// A Windows key switch took a new owner: written at once while held,
    /// else the flow's pending choice. A choice `state.ini` does not take is
    /// said, and the switch keeps showing what holds.
    pub(super) fn choose_win_key(&mut self, switch: KeySwitch, owner: WinKeyOwner) {
        let mut choice = KeyChoice {
            phase: self.takeover.phase,
            flow_open: self.takeover.flow_open,
            pending: &mut self.takeover.flow_win_keys,
            stored: &mut self.screens.state.shell,
            installation: self.takeover.installation.as_deref(),
            state_path: self.screens.state_path.as_deref(),
        };
        match choice.choose(switch, owner, save_shell_win_keys) {
            Ok(()) => self.sync_win_key_hook(),
            Err(error) => eprintln!("hexway: the Windows key choice could not be saved: {error}"),
        }
    }

    /// The switches' keys as they hold now, before any `config.ini` lock.
    pub(in crate::app::state) fn chosen_win_keys(&self) -> ShellWinKeys {
        let side = &self.takeover;
        chosen_keys(
            side.phase,
            side.flow_open,
            side.flow_win_keys,
            &self.screens.state.shell,
            side.installation.as_deref(),
        )
    }

    /// The flow starts from the keys stored for this installation.
    pub(super) fn seed_flow_win_keys(&mut self) {
        self.takeover.flow_win_keys = self
            .screens
            .state
            .shell
            .win_keys_here(self.takeover.installation.as_deref());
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
