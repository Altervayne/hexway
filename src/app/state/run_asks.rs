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
//! what was shown and nothing runs. An ask for something an imported setup
//! brought says it came from one.

// -- Crate Imports --
use super::AppState;
use super::routines::plan::{ask_line_of, hive_step_name, with_expansion, work_of};
use super::routines::window_plan::window_work;
use super::run_ask_rules::{ask_of, changed_since_asked, is_elevated_action, untrusted_of};
use super::start_close::StartClose;
use crate::config::{HiveRecord, Runnable, StepRun, TileTarget, came_from_import, is_shelf_record};
use crate::locale::{TemplateKey, TextKey};
use crate::ui::copy::{builtin_name, routine_name, seconds_text, without_marks};
use crate::ui::{AskAnswer, AskLine, Landing, RunAsk, StartRun};

const CHANGED: TextKey = TextKey::new("trust.changed");
const INTRO_IMPORTED: TextKey = TextKey::new("trust.intro_imported");
const COMMAND_STEP: TemplateKey<2> = TemplateKey::new("trust.step.command", ["name", "line"]);
const COMMAND_GONE: TemplateKey<1> = TemplateKey::new("trust.step.command_gone", ["command"]);
const WAITS: TemplateKey<1> = TemplateKey::new("trust.step.waits", ["time"]);
const BRINGS_HIVE: TemplateKey<1> = TemplateKey::new("trust.step.hive", ["hive"]);
const USES_OPEN: TemplateKey<1> = TemplateKey::new("trust.step.uses_open", ["line"]);
const OPENS: TemplateKey<1> = TemplateKey::new("trust.step.opens", ["target"]);
const OPENS_ELEVATED: TemplateKey<1> = TemplateKey::new("trust.step.opens_elevated", ["target"]);

impl AppState {
    /// A run Start asked for: ask first when it needs to, otherwise run it as
    /// Start closes.
    pub(super) fn run_or_ask(&mut self, run: StartRun) {
        let run = self.terminal_command(run);
        match self.ask_before(&run) {
            Some(ask) => self.show_run_ask(ask),
            None => self.close_start_and_run(run),
        }
    }

    /// Show `ask` in Start, which is open; nothing runs until it is answered.
    pub(super) fn show_run_ask(&mut self, ask: RunAsk) {
        let outcome = self.start.start.show_ask(ask);
        self.start.handle.invalidate_all();
        self.arm_start_deadline(outcome.deadline);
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
        if changed_since_asked(&self.untrusted_for(&ask.run, self.rebuilt_by(&ask.run))) {
            eprintln!("hexway: it changed while you were asked; nothing ran");
            self.refresh_start_layout(Landing {
                announcement: Some(self.catalog().text(CHANGED).to_owned()),
                ..Landing::default()
            });
            return;
        }
        if self.rebuild_answered(&ask.run) {
            return;
        }
        self.close_start_and_run(ask.run);
    }

    /// Close Start and do `run`. What opens where Start stood reads that
    /// first: closing forgets it, at once with animations off.
    fn close_start_and_run(&mut self, run: StartRun) {
        self.note_run_origin();
        self.note_start_stand();
        self.close_start(StartClose::HandOver);
        self.run_from_start(run);
        self.forget_start_stand();
    }

    /// The chip of a run started now sits by the bar Start opened from.
    fn note_run_origin(&mut self) {
        if let Some(bar) = self.start.opened_from {
            self.runs.started_from = Some(bar);
        }
    }

    /// The records a run needs trusted that are not, at their fingerprints
    /// now: a routine's on what its steps run, `rebuilt` the hive it
    /// rebuilds.
    fn untrusted_for(&self, run: &StartRun, rebuilt: Option<&HiveRecord>) -> Vec<(String, String)> {
        if let Some(untrusted) = self.untrusted_routine(run, rebuilt) {
            return untrusted;
        }
        let store = self.settings.session.store();
        untrusted_of(store, run, &|record, fingerprint| {
            self.runs.trusts(record, fingerprint)
        })
    }

    /// The ask a run needs, if it needs one. One for a record an import
    /// brought says so.
    pub(super) fn ask_before(&self, run: &StartRun) -> Option<RunAsk> {
        self.ask_in(run, self.rebuilt_by(run))
    }

    /// `ask_before`, for a run that rebuilds `rebuilt` when it is given.
    pub(super) fn ask_in(&self, run: &StartRun, rebuilt: Option<&HiveRecord>) -> Option<RunAsk> {
        let untrusted = self.untrusted_for(run, rebuilt);
        let store = self.settings.session.store();
        let imported = untrusted
            .iter()
            .any(|(record, _)| !record.is_empty() && came_from_import(store, record));
        let (name, lines, asks_anyway) = self.describe_run(run, rebuilt)?;
        let mut ask = ask_of(run, &name, lines, asks_anyway, untrusted, self.catalog())?;
        if imported {
            ask.intro = self.catalog().text(INTRO_IMPORTED).to_owned();
        }
        Some(ask)
    }

    /// What a run would do, step by step, and whether it asks even when
    /// trusted: a step cannot be undone, or a command asks every time.
    fn describe_run(
        &self,
        run: &StartRun,
        rebuilt: Option<&HiveRecord>,
    ) -> Option<(String, Vec<AskLine>, bool)> {
        let records = self.settings.session.store().start();
        let catalog = self.catalog();
        let command_named = |id: &str| records.commands().iter().find(|command| command.id == id);
        let app_name = |name: &str| self.apps.app_name(name);
        let line_of = |run: &Runnable| AskLine {
            text: ask_line_of(run, catalog, &app_name),
            critical: run.is_destructive(),
        };
        match run {
            StartRun::Command {
                target: TileTarget::Command(id),
                ..
            } => {
                let command = command_named(id)?;
                let asks = records.asks_anyway(&TileTarget::Command(id.clone()));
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
                let asks = records.asks_anyway(&TileTarget::Routine(id.clone()));
                let own = self.own_runs_of(routine, rebuilt);
                let lines = routine
                    .steps
                    .iter()
                    .zip(&own)
                    .map(|(step, own)| {
                        let run = match &step.run {
                            StepRun::Do(stored) => Some(own.as_deref().unwrap_or(stored)),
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
                            StepRun::Do(stored) => line_of(run.unwrap_or(stored)),
                            StepRun::Command(command) => match command_named(command) {
                                Some(command) => {
                                    let line = ask_line_of(&command.run, catalog, &app_name);
                                    AskLine {
                                        text: catalog.fill(COMMAND_STEP, [&command.name, &line]),
                                        critical: command.run.is_destructive(),
                                    }
                                }
                                None => AskLine {
                                    text: catalog
                                        .fill(COMMAND_GONE, [&format!("command.{command}")]),
                                    critical: false,
                                },
                            },
                            StepRun::Wait(milliseconds) => AskLine {
                                text: catalog.fill(WAITS, [&seconds_text(*milliseconds, catalog)]),
                                critical: false,
                            },
                            StepRun::Hive(id) => AskLine {
                                text: catalog.fill(
                                    BRINGS_HIVE,
                                    [&hive_step_name(self.settings.session.store().hives(), id)
                                        .render(catalog)],
                                ),
                                critical: false,
                            },
                        };
                        if uses_open {
                            line.text = catalog.fill(USES_OPEN, [&line.text]);
                        }
                        line
                    })
                    .collect();
                Some((routine_name(&routine.name, catalog), lines, asks))
            }
            StartRun::Open { target, label, .. } | StartRun::OpenElevated { target, label, .. } => {
                let opened = match target {
                    TileTarget::Path(path) | TileTarget::Url(path) => path,
                    TileTarget::Builtin(token) if is_elevated_action(run) => catalog.text(builtin_name(token)?),
                    _ => return None,
                };
                // The action's name says it is one run as administrator.
                let opens = if matches!(run, StartRun::OpenElevated { .. }) && !is_elevated_action(run) {
                    OPENS_ELEVATED
                } else {
                    OPENS
                };
                // A shelf's file opens by its path as it is.
                let shelf = matches!(run, StartRun::Open { record: Some(record), .. } if is_shelf_record(record));
                let text = with_expansion(catalog.fill(opens, [&without_marks(opened)]), if shelf { "" } else { opened }, catalog);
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
