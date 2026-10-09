//! Asking before a run. A quick command that opens or runs something, every
//! routine with each such command its steps name, and a tile about to open a
//! path or a URL (an app tile falling back to its program included) need the
//! person's trust on this machine, checked on the record being activated and
//! on what it would actually run; a step that cannot be undone, or a command
//! that asks every time, asks even when trusted. The ask shows every step in
//! full inside Start, saying when a step uses its app's window already open,
//! and carries the fingerprints of what it showed: Trust writes exactly those
//! to `trust.ini` (through the writer), Run once trusts them for this
//! session, and Esc runs nothing. A path with no record to trust can only be
//! run once. If what runs changed while the ask was open, the answer trusts
//! what was shown and nothing runs.

// -- Crate Imports --
use super::AppState;
use super::routine_plan::{ask_line_of, hive_step_name, seconds_text, work_of};
use super::routine_window_plan::window_work;
use super::run_ask_rules::{ask_of, changed_since_asked, untrusted_of};
use crate::config::{Runnable, StepRun, TileTarget};
use crate::platform::expand_environment_variables;
use crate::ui::{AskAnswer, AskLine, Landing, RunAsk, StartRun};

impl AppState {
    /// A run Start asked for: ask first when it needs to, otherwise run it as
    /// Start closes.
    pub(super) fn run_or_ask(&mut self, run: StartRun) {
        match self.ask_before(&run) {
            Some(ask) => {
                let outcome = self.start.start.show_ask(ask);
                self.start.handle.invalidate_all();
                self.arm_start_deadline(outcome.deadline);
            }
            None => {
                self.note_run_origin();
                self.close_start(true);
                self.run_from_start(run);
            }
        }
    }

    /// The ask was answered: trust what it showed as the answer says, then run
    /// it, unless it changed meanwhile.
    pub(super) fn on_ask_answered(&mut self, ask: RunAsk, answer: AskAnswer) {
        for (record, fingerprint) in &ask.trust {
            match answer {
                AskAnswer::Trust => self.runs.trust.trust(record, fingerprint),
                AskAnswer::RunOnce => self.runs.session_trust.trust(record, fingerprint),
            }
        }
        if answer == AskAnswer::Trust && !ask.trust.is_empty() {
            match (&self.runs.trust_path, &self.workers.settings_writer) {
                (Some(path), Some(writer)) => writer.trust(path.clone(), ask.trust.clone()),
                _ => eprintln!("hexway: trust.ini has no place to go; trusted for this session"),
            }
        }
        if changed_since_asked(&self.untrusted_for(&ask.run)) {
            eprintln!("hexway: it changed while you were asked; nothing ran");
            self.refresh_start_layout(Landing {
                announcement: Some("It changed while you were asked; nothing ran.".to_owned()),
                ..Landing::default()
            });
            return;
        }
        if self.rebuild_answered(&ask.run) {
            return;
        }
        self.note_run_origin();
        self.close_start(true);
        self.run_from_start(ask.run);
    }

    /// The chip of a run started now sits by the bar Start opened from.
    fn note_run_origin(&mut self) {
        if let Some(bar) = self.start.opened_from {
            self.runs.started_from = Some(bar);
        }
    }

    /// The records a run needs trusted that are not, at their fingerprints
    /// now.
    fn untrusted_for(&self, run: &StartRun) -> Vec<(String, String)> {
        let store = self.settings.session.store();
        untrusted_of(store.start(), store.pins(), run, &|record, fingerprint| {
            self.runs.trusts(record, fingerprint)
        })
    }

    /// The ask a run needs, if it needs one.
    pub(super) fn ask_before(&self, run: &StartRun) -> Option<RunAsk> {
        let untrusted = self.untrusted_for(run);
        let (name, lines, asks_anyway) = self.describe_run(run)?;
        ask_of(run, &name, lines, asks_anyway, untrusted)
    }

    /// What a run would do, step by step, and whether it asks even when
    /// trusted: a step cannot be undone, or a command asks every time.
    fn describe_run(&self, run: &StartRun) -> Option<(String, Vec<AskLine>, bool)> {
        let records = self.settings.session.store().start();
        let command_named = |id: &str| records.commands().iter().find(|command| command.id == id);
        let line_of = |run: &Runnable| AskLine {
            text: ask_line_of(run),
            critical: run.is_destructive(),
        };
        match run {
            StartRun::Command {
                target: TileTarget::Command(id),
                ..
            } => {
                let command = command_named(id)?;
                let asks = command.ask_first || command.run.is_destructive();
                Some((command.name.clone(), vec![line_of(&command.run)], asks))
            }
            StartRun::Command {
                target: TileTarget::Routine(id),
                ..
            } => {
                let routine = records
                    .routines()
                    .iter()
                    .find(|routine| routine.id == *id)?;
                let mut asks = false;
                let lines = routine
                    .steps
                    .iter()
                    .map(|step| {
                        asks |= step.ask_first;
                        let run = match &step.run {
                            StepRun::Do(run) => Some(run),
                            StepRun::Command(command) => {
                                command_named(command).map(|command| &command.run)
                            }
                            StepRun::Wait(_) | StepRun::Hive(_) => None,
                        };
                        let uses_open = run.is_some_and(|run| {
                            window_work(step, Some(run), &work_of(run), self.apps.list())
                                .is_some_and(|window| window.uses_open_window())
                        });
                        let mut line = match &step.run {
                            StepRun::Do(run) => {
                                asks |= run.is_destructive();
                                line_of(run)
                            }
                            StepRun::Command(command) => match command_named(command) {
                                Some(command) => {
                                    asks |= command.ask_first || command.run.is_destructive();
                                    AskLine {
                                        text: format!(
                                            "{}: {}",
                                            command.name,
                                            ask_line_of(&command.run)
                                        ),
                                        critical: command.run.is_destructive(),
                                    }
                                }
                                None => AskLine {
                                    text: format!("command.{command}, which is gone"),
                                    critical: false,
                                },
                            },
                            StepRun::Wait(milliseconds) => AskLine {
                                text: format!("Waits {}", seconds_text(*milliseconds)),
                                critical: false,
                            },
                            StepRun::Hive(id) => AskLine {
                                text: format!(
                                    "Brings {} forward",
                                    hive_step_name(self.settings.session.store().hives(), id)
                                ),
                                critical: false,
                            },
                        };
                        if uses_open {
                            line.text.push_str("; uses the open one if there is one");
                        }
                        line
                    })
                    .collect();
                Some((routine.name.clone(), lines, asks))
            }
            StartRun::Open { target, label, .. } | StartRun::OpenElevated { target, label, .. } => {
                let opened = match target {
                    TileTarget::Path(path) | TileTarget::Url(path) => path,
                    _ => return None,
                };
                let elevated = if matches!(run, StartRun::OpenElevated { .. }) {
                    " as administrator"
                } else {
                    ""
                };
                let expanded = expand_environment_variables(opened);
                let text = if expanded == *opened {
                    format!("Opens {opened}{elevated}")
                } else {
                    format!("Opens {opened}{elevated} [here: {expanded}]")
                };
                Some((
                    label.clone(),
                    vec![AskLine {
                        text,
                        critical: false,
                    }],
                    false,
                ))
            }
            _ => None,
        }
    }
}
