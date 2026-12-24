//! Running from outside Start: a routine or quick command by its hotkey, the
//! editor's Test run or the quick ring, and what else the ring opens. What
//! runs is what is saved. One that needs trust or asks first opens Start and
//! asks there, every step in full, as a tile's run does; one that needs
//! nothing runs at once.

// -- Crate Imports --
use super::super::AppState;
use super::super::start_lifecycle::StartSource;
use crate::config::TileTarget;
use crate::ui::StartRun;

impl AppState {
    /// Run the routine or command written as `section`.
    pub(in crate::app::state) fn run_record(&mut self, section: &str) {
        let target = match section.split_once('.') {
            Some(("routine", id)) => TileTarget::Routine(id.to_owned()),
            Some(("command", id)) => TileTarget::Command(id.to_owned()),
            _ => return,
        };
        let records = self.settings.session.store().start();
        let label = match &target {
            TileTarget::Routine(id) => self.routine_name_of(id),
            _ => records
                .commands()
                .iter()
                .find(|command| TileTarget::Command(command.id.clone()) == target)
                .map(|command| command.name.clone())
                .unwrap_or_default(),
        };
        self.run_or_ask_in_start(StartRun::Command { target, label });
    }

    /// Do `run` at once when it asks nothing; else open Start and ask there.
    /// Nothing runs when Start cannot open to ask.
    pub(in crate::app::state) fn run_or_ask_in_start(&mut self, run: StartRun) {
        let run = self.terminal_command(run);
        if self.ask_before(&run).is_none() {
            self.run_from_start(run);
            return;
        }
        self.open_start(StartSource::Hotkey);
        if self.start.visible {
            self.run_or_ask(run);
        }
    }
}
