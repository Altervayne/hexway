//! The rule that asks before a run even when the run is trusted: a command
//! marked "Ask first", or one that cannot be undone, asks every time, and a
//! routine asks when any of its steps would, a step that runs a command
//! taking that command's rule.

// -- Crate Imports --
use super::StartRecords;
use super::runnable::StepRun;
use super::target::TileTarget;

impl StartRecords {
    /// Whether running `target` asks every time, trusted or not.
    pub fn asks_anyway(&self, target: &TileTarget) -> bool {
        let command_asks = |id: &str| {
            self.commands
                .iter()
                .find(|command| command.id == id)
                .is_some_and(|command| command.ask_first || command.run.is_destructive())
        };
        match target {
            TileTarget::Command(id) => command_asks(id),
            TileTarget::Routine(id) => self
                .routines
                .iter()
                .find(|routine| routine.id == *id)
                .is_some_and(|routine| {
                    routine.steps.iter().any(|step| {
                        step.ask_first
                            || match &step.run {
                                StepRun::Do(run) => run.is_destructive(),
                                StepRun::Command(command) => command_asks(command),
                                StepRun::Wait(_) | StepRun::Hive(_) => false,
                            }
                    })
                }),
            _ => false,
        }
    }
}
