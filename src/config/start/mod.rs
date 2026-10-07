//! Start's records in `settings.ini`: pages, folders, tiles, quick commands,
//! routines and their steps, and hidden apps, each an id-keyed record on the
//! shipped line model. Reading checks every record and reports what it cannot
//! use; nothing here writes, and nothing is ever renumbered or repaired on
//! load. The effective layout (`layout`) adds what has no record: the
//! `config.ini` launchers no tile names, and the first-run seed when the file
//! holds no layout at all.

// Submodules.
mod arrange;
mod command;
mod executable;
mod flow;
mod hotkey;
mod icon;
mod layout;
mod layout_records;
mod names;
mod problem;
mod record_id;
mod routine;
mod seed;
mod size;
#[cfg(test)]
mod start_tests;
mod target;
mod tile_resolve;

// -- Crate Imports --
use super::diagnostic::{Diagnostic, DiagnosticKind};
use super::ini::{IniDocument, IniEntry, IniSection};
use super::record_span::RecordHealth;
use command::{check_hidden_app, read_command};
use layout_records::{
    FolderRecord, PageRecord, TileParent, TileRecord, read_folder, read_page, read_tile,
};
use names::{StartClass, parse_record_name, start_class_of};
use routine::{StepRecord, read_routine, read_step};

pub use arrange::{ArrangeRefusal, ItemAddress, LayoutEdit, PageAddress, arrange};
use command::CommandRecord;
pub use flow::{CellPlacement, GRID_COLUMNS, GRID_ROWS, flow_cells};
pub use hotkey::{HotkeyChord, HotkeyKey, HotkeySetting};
pub use layout::{
    StartItem, StartLayout, StartPage, StartTile, launcher_named, resolve_start_layout,
};
pub(in crate::config) use names::{is_start_record_name, record_class_token};
pub use problem::StartProblem;
#[cfg(test)]
pub use record_id::IdSource;
pub use record_id::SystemIdSource;
pub(in crate::config) use record_id::id_part;
use routine::RoutineRecord;
pub use size::TileSize;
pub use target::TileTarget;

// #################
// # Start records #
// #################

/// Every usable Start record in `settings.ini`, in file order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartRecords {
    pages: Vec<PageRecord>,
    folders: Vec<FolderRecord>,
    tiles: Vec<TileRecord>,
    commands: Vec<CommandRecord>,
    routines: Vec<RoutineRecord>,
    /// Whether the file holds any page, folder or tile record, of any health.
    /// Only a file with none shows the seed.
    has_layout: bool,
    /// The name of every record the file holds, of any class and any health,
    /// in file order: an edit never reuses one of their ids, and a reset
    /// removes every layout one.
    span_names: Vec<String>,
}

/// Where record problems go while a file is read.
pub(in crate::config) struct StartRecordSink<'a> {
    pub(in crate::config) diagnostics: &'a mut Vec<Diagnostic>,
}

impl StartRecordSink<'_> {
    /// A problem with the record `section` opens.
    pub(in crate::config) fn problem(&mut self, section: &IniSection, problem: StartProblem) {
        self.problem_at(section.line_number, &section.name, problem);
    }

    fn problem_at(&mut self, line_number: usize, record: &str, problem: StartProblem) {
        self.diagnostics.push(Diagnostic::new(
            line_number,
            DiagnosticKind::StartRecord {
                record: record.to_owned(),
                problem,
            },
        ));
    }

    /// A key the record's class does not know.
    pub(in crate::config) fn unknown_key(&mut self, section: &IniSection, entry: &IniEntry) {
        self.diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::UnknownKey {
                section: section.name.clone(),
                key: entry.key.clone(),
            },
        ));
    }
}

// ###########
// # Reading #
// ###########

/// Read every Start record of a parsed `settings.ini`, reporting what cannot be
/// used.
pub(in crate::config) fn read_start_records(
    document: &IniDocument,
    diagnostics: &mut Vec<Diagnostic>,
) -> StartRecords {
    let mut sink = StartRecordSink { diagnostics };
    let mut records = StartRecords {
        has_layout: document
            .spans()
            .iter()
            .any(|span| start_class_of(&span.name).is_some_and(StartClass::is_layout)),
        span_names: document
            .spans()
            .iter()
            .map(|span| span.name.clone())
            .collect(),
        ..StartRecords::default()
    };
    // A step whose lines cannot be read still names its routine in its header.
    let mut broken_steps: Vec<(String, String, usize)> = document
        .spans()
        .iter()
        .filter(|span| span.health != RecordHealth::Intact)
        .filter_map(|span| {
            step_routine(&span.name).map(|routine| (routine, span.name.clone(), span.header_line))
        })
        .collect();
    let mut steps: Vec<StepRecord> = Vec::new();

    for section in document.sections() {
        let name = match parse_record_name(&section.name) {
            None => continue,
            Some(Err(())) => {
                sink.problem(section, StartProblem::BadName);
                if let Some(routine) = step_routine(&section.name) {
                    broken_steps.push((routine, section.name.clone(), section.line_number));
                }
                continue;
            }
            Some(Ok(name)) => name,
        };
        match name.class {
            StartClass::Page => records.pages.push(read_page(section, &name, &mut sink)),
            StartClass::Folder => records
                .folders
                .extend(read_folder(section, &name, &mut sink)),
            StartClass::Tile => records.tiles.extend(read_tile(section, &name, &mut sink)),
            StartClass::Command => records
                .commands
                .extend(read_command(section, &name, &mut sink)),
            StartClass::Routine => records
                .routines
                .push(read_routine(section, &name, &mut sink)),
            StartClass::RoutineStep => steps.push(read_step(section, &name, &mut sink)),
            StartClass::HiddenApp => check_hidden_app(section, &mut sink),
        }
    }

    settle_routines(&mut records, steps, broken_steps, &mut sink);
    report_orphans(&records, &mut sink);
    records
}

/// The routine id a step's name starts with, when the name is a step's at all.
pub(in crate::config) fn step_routine(name: &str) -> Option<String> {
    if start_class_of(name) != Some(StartClass::RoutineStep) {
        return None;
    }
    let rest = name.split_once('.')?.1;
    let routine = rest.split('.').next()?;
    names::is_id(routine).then(|| routine.to_ascii_lowercase())
}

/// Count each routine's steps and set it aside when any of them cannot be
/// used, a command it names is missing, or a step of it cannot be read.
fn settle_routines(
    records: &mut StartRecords,
    steps: Vec<StepRecord>,
    broken_steps: Vec<(String, String, usize)>,
    sink: &mut StartRecordSink<'_>,
) {
    for step in steps {
        let step_name = format!("routine_step.{}.{}", step.routine, step.id);
        let Some(routine) = records
            .routines
            .iter_mut()
            .find(|routine| routine.id == step.routine)
        else {
            let owner = format!("routine.{}", step.routine);
            sink.problem_at(
                step.line_number,
                &step_name,
                StartProblem::OrphanStep { routine: owner },
            );
            continue;
        };
        routine.step_count += 1;
        let missing_command = step
            .command
            .as_ref()
            .filter(|command| !records.commands.iter().any(|known| &known.id == *command))
            .map(|command| StartProblem::BadExecutableValue {
                key: format!("target (command.{command} is missing or not used)"),
            });
        if let Some(problem) = step.verdict.err().or(missing_command) {
            sink.problem_at(step.line_number, &step_name, problem);
            if routine.usable {
                routine.usable = false;
                let line = step.line_number;
                let record = format!("routine.{}", routine.id);
                sink.problem_at(
                    line,
                    &record,
                    StartProblem::RoutineStepUnusable { step: step.id },
                );
            }
        }
    }
    for (routine_id, step_name, line_number) in broken_steps {
        if let Some(routine) = records
            .routines
            .iter_mut()
            .find(|routine| routine.id == routine_id)
        {
            routine.step_count += 1;
            routine.usable = false;
            let record = format!("routine.{}", routine.id);
            let step = step_name.rsplit('.').next().unwrap_or_default().to_owned();
            sink.problem_at(
                line_number,
                &record,
                StartProblem::RoutineStepUnusable { step },
            );
        }
    }
}

/// Report, once per parent, the folders and tiles whose page or folder is
/// missing or not used.
fn report_orphans(records: &StartRecords, sink: &mut StartRecordSink<'_>) {
    let page_exists = |id: &str| records.pages.iter().any(|page| page.id == id);
    let folder_shown = |id: &str| {
        records
            .folders
            .iter()
            .any(|folder| folder.id == id && page_exists(&folder.page))
    };
    let mut orphans: Vec<(String, usize, usize)> = Vec::new();
    let mut note = |parent: String, line_number: usize| match orphans
        .iter_mut()
        .find(|(name, _, _)| *name == parent)
    {
        Some((_, count, _)) => *count += 1,
        None => orphans.push((parent, 1, line_number)),
    };
    for folder in &records.folders {
        if !page_exists(&folder.page) {
            note(format!("page.{}", folder.page), folder.line_number);
        }
    }
    for tile in &records.tiles {
        match &tile.parent {
            TileParent::Page(page) if !page_exists(page) => {
                note(format!("page.{page}"), tile.line_number);
            }
            TileParent::Folder(folder) if !folder_shown(folder) => {
                note(format!("folder.{folder}"), tile.line_number);
            }
            _ => {}
        }
    }
    for (parent, count, line_number) in orphans {
        sink.problem_at(line_number, &parent, StartProblem::OrphansOf { count });
    }
}
