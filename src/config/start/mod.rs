//! Start's records in `settings.ini`: pages, folders, tiles, quick commands,
//! routines and their steps, and hidden apps, each an id-keyed record on the
//! shipped line model. Reading checks every record and reports what it cannot
//! use; nothing here writes, and nothing is ever renumbered or repaired on
//! load. The effective layout (`layout`) adds what has no record: the
//! `config.ini` launchers no tile names, and the first-run seed when the file
//! holds no layout at all.

// Submodules.
mod app_icon;
mod appearance;
mod arrange;
mod asks_anyway;
mod cell_report;
mod command;
mod default_name;
mod editor;
mod empty_start;
mod executable;
mod flow;
mod footprint;
mod grid;
mod grid_pages;
mod hotkey;
mod icon;
mod label;
mod layout;
mod layout_records;
mod layout_slots;
mod layout_walk;
mod names;
mod placement;
mod problem;
mod quickbar_path;
mod record_id;
mod routine;
mod routine_settle;
#[cfg(test)]
mod routine_window_tests;
mod runnable;
mod seed;
mod size;
#[cfg(test)]
mod start_tests;
mod step_placement;
mod step_window;
mod target;
mod terminal_choice;
mod tile_resolve;
mod trust_carry;
mod trust_verdict;
mod window_matcher;

// -- Crate Imports --
use super::diagnostic::Diagnostic;
use super::ini::IniDocument;
use super::record_span::RecordHealth;
use command::{check_hidden_app, read_command};
use label::{LabelRecord, read_label};
use layout_records::{
    FolderRecord, PageRecord, TileParent, TileRecord, read_folder, read_page, read_tile,
};
use names::{StartClass, parse_record_name, start_class_of};
use routine::{StepRecord, read_routine, read_step};
use routine_settle::settle_routines;

pub use app_icon::{AppIcon, AppIconTarget, app_icon_for};
pub(in crate::config) use app_icon::app_icon_operations;
pub use appearance::{IconMode, IconShape, TileAppearance, TileIcon};
pub(in crate::config) use appearance::{fraction_text, icon_text, parse_focus, parse_icon, parse_percent};
pub use arrange::{
    ArrangeRefusal, EditLabel, EditSaid, ItemAddress, LayoutEdit, PageAddress, arrange,
};
pub(in crate::config) use arrange::{launcher_tile_operations, materialize_layout};
pub use default_name::{DefaultName, ItemName};
pub use empty_start::empty_start_page;
pub use editor::{
    EditorRecords, RecordEdit, RecordKeys, RecordRefusal, RoutineEntries, StepEntries,
    editor_records, join_arguments, record_operations, split_arguments,
};
#[cfg(test)]
pub(crate) use default_name::test_folder_name;
#[cfg(test)]
pub(in crate::config) use self::{
    app_icon::APP_ICON_KEYS, executable::RUN_KEYS, layout_records::TILE_KEYS, routine::PLACEMENT_KEYS,
    step_window::MATCH_KEYS,
};
pub use command::{CommandLine, CommandRecord};
pub use flow::{CellPlacement, GRID_COLUMNS, GRID_ROWS, flow_cells};
pub use footprint::{Footprint, FootprintBounds, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS};
pub use label::{LABEL_TEXT_CAP, LabelAlign, StartLabel, normalize_label_text};
pub use grid::{Anchor, at as cell_at, first_free, inside as on_grid, kept_inside, make_room};
pub use hotkey::{ChordConcern, HotkeyChord, HotkeyKey, HotkeySetting};
pub use layout::{
    LayoutNotice, StartItem, StartLayout, StartPage, StartTile, launcher_named, resolve_start_layout,
};
pub(in crate::config) use layout_records::{read_order, report_known_keys as report_record_keys};
pub(in crate::config) use names::is_id as is_record_id;
pub use placement::{
    Direction, Frame, PlacementRect, ScreenChoice, WHOLE, WindowState, ZONES, ZonePlace,
};
pub(in crate::config) use placement::parse_rect;
pub use problem::StartProblem;
pub(in crate::config) use problem::StartRecordSink;
pub use quickbar_path::{BandChange, add_path_to_quickbar, band_change, path_name};
pub(in crate::config) use record_id::IdDrawer;
pub(in crate::config) use record_id::id_part;
pub use record_id::{IdSource, SystemIdSource};
pub use routine::RoutineRecord;
pub use runnable::{OnFailure, RoutineStep, RunWindow, Runnable, StepRun, quoted_if_spaced};
pub use size::TileSize;
pub use step_window::WindowPlace;
pub(in crate::config) use step_window::read_matcher;
pub use target::TileTarget;
pub use terminal_choice::TerminalChoice;
pub use trust_carry::{carried_trust, made_routine_trust, trust_fingerprints};
pub use trust_verdict::{untrusted_records, untrusted_tile};
pub use window_matcher::{IfOpen, TitleRule, WindowMatcher};

// #################
// # Start records #
// #################

/// Every usable Start record in `settings.ini`, in file order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartRecords {
    pages: Vec<PageRecord>,
    folders: Vec<FolderRecord>,
    tiles: Vec<TileRecord>,
    labels: Vec<LabelRecord>,
    commands: Vec<CommandRecord>,
    routines: Vec<RoutineRecord>,
    /// The person's icons for apps, the first for each app.
    app_icons: Vec<AppIcon>,
    /// Whether the file holds any page, folder or tile record, of any health.
    /// Only a file with none shows the seed.
    has_layout: bool,
    /// The name of every record the file holds, of any class and any health,
    /// in file order: an edit never reuses one of their ids, and a reset
    /// removes every layout one.
    span_names: Vec<String>,
}

impl StartRecords {
    /// Every record name the file holds, of any class and any health.
    pub(in crate::config) fn span_names(&self) -> &[String] {
        &self.span_names
    }

    /// Whether Start shows its first tiles: the file holds no layout record.
    pub fn shows_seed(&self) -> bool {
        !self.has_layout
    }

    /// The usable quick commands, in file order.
    pub fn commands(&self) -> &[CommandRecord] {
        &self.commands
    }

    /// Every routine, used or not, in file order.
    pub fn routines(&self) -> &[RoutineRecord] {
        &self.routines
    }

    /// The person's icons for apps, in file order.
    pub fn app_icons(&self) -> &[AppIcon] {
        &self.app_icons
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
            .any(|span| start_class_of(&span.name).is_some_and(StartClass::holds_tiles)),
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
            StartClass::Label => records.labels.extend(read_label(section, &name, &mut sink)),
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

    records.app_icons = app_icon::read_app_icons(document, &mut sink);
    settle_routines(&mut records, steps, broken_steps, &mut sink);
    report_orphans(&records, &mut sink);
    cell_report::report_cell_clashes(&records, &mut sink);
    records
}

/// Whether `name` is a record of a layout class (a page, a folder, a tile, a
/// label): what Start's Reset removes, and an import replacing the pages.
pub(in crate::config) fn is_layout_record(name: &str) -> bool {
    start_class_of(name).is_some_and(StartClass::is_layout)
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

/// Report, once per parent, the folders, labels and tiles whose page or
/// folder is missing or not used.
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
    for (page, line_number) in records
        .folders
        .iter()
        .map(|folder| (&folder.page, folder.line_number))
        .chain(records.labels.iter().map(|label| (&label.page, label.line_number)))
    {
        if !page_exists(page) {
            note(format!("page.{page}"), line_number);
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
