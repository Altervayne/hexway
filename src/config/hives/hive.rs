//! Hives: `[hive.<id>]` records with their members and arrangements, read
//! into one value per hive in the bar's order. A hive is a named set of
//! window rules, never handles, so it needs no trust: it only arranges
//! windows already open. Its rebuild routine, when it names one, runs under
//! that routine's own trust. A member or an arrangement that cannot be read
//! fails alone and stays in the file; a hive with no member is valid.

// -- Crate Imports --
use super::arrangement::{HiveArrangement, read_arrangement};
use super::arrangement_choice::set_aside_repeats;
use super::hive_keys::HiveMode;
use super::member::{HiveMember, read_member};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::record_span::RecordHealth;
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::{
    HotkeySetting, RoutineRecord, StartProblem, StartRecordSink, TileAppearance, is_record_id,
    read_order, report_record_keys,
};
use crate::config::values::{non_empty_value, parse_bool, read_value};

/// The keys a hive knows besides the shared icon keys.
const HIVE_KEYS: [&str; 7] = [
    "name", "order", "mode", "lead", "rebuild", "reopen", "hotkey",
];

/// The longest name a hive, or one of its members, takes where it is typed,
/// in characters. A longer one in the file is read whole.
pub const LONGEST_HIVE_NAME: usize = 40;

// ##########
// # Record #
// ##########

/// One hive, with its members and arrangements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveRecord {
    /// The id in lower case.
    pub id: String,
    pub name: Option<String>,
    /// Its mark: the object colour and its own icon.
    pub appearance: TileAppearance,
    /// The mode it names; `None` follows `[hives] default_mode`.
    pub mode: Option<HiveMode>,
    /// The member that comes to the front, as written and found.
    pub lead: Option<String>,
    /// The routine that reopens its closed members, by id.
    pub rebuild: Option<String>,
    pub reopen: Option<bool>,
    pub hotkey: HotkeySetting,
    /// Every member, used or not, in their order.
    pub members: Vec<HiveMember>,
    /// Every arrangement, in file order.
    pub arrangements: Vec<HiveArrangement>,
    /// The header line of each arrangement record of it that cannot be read:
    /// a broken line, or a setup naming no screen record.
    pub(in crate::config) unreadable_arrangements: Vec<usize>,
    pub(in crate::config) line_number: usize,
}

impl HiveRecord {
    /// The record's section name.
    pub fn record_name(&self) -> String {
        format!("hive.{}", self.id)
    }

    /// The name it shows: its own, or `unnamed`, the name the interface
    /// words for a hive with none.
    pub fn name_or<'name>(&'name self, unnamed: &'name str) -> &'name str {
        self.name.as_deref().unwrap_or(unnamed)
    }

    /// The mode a click brings it forward in, given the default.
    pub fn mode_or(&self, default: HiveMode) -> HiveMode {
        self.mode.unwrap_or(default)
    }

    /// The member that comes to the front: the one `lead` names, else the
    /// first usable one.
    pub fn lead_member(&self) -> Option<&HiveMember> {
        self.lead
            .as_ref()
            .and_then(|lead| self.members.iter().find(|member| member.id == *lead))
            .filter(|member| member.is_usable())
            .or_else(|| self.members.iter().find(|member| member.is_usable()))
    }

    /// Whether a click reopens its closed members: written, else whenever it
    /// names a rebuild routine.
    pub fn reopens(&self) -> bool {
        self.rebuild.is_some() && self.reopen.unwrap_or(true)
    }
}

// ###########
// # Reading #
// ###########

/// Every hive in the bar's order: by `order`, ties and absent orders by file
/// position. `routines` and `screens` (usable screen record ids) are what a
/// hive's references must name.
pub(in crate::config) fn read_hives(
    document: &IniDocument,
    routines: &[RoutineRecord],
    screens: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<HiveRecord> {
    let mut sink = StartRecordSink { diagnostics };
    let mut hives: Vec<(Option<u32>, HiveRecord)> = Vec::new();
    for section in document.sections() {
        if record_class_of(&section.name) == Some(RecordClass::Hive) {
            if let Some(read) = read_hive(section, routines, &mut sink) {
                hives.push(read);
            }
        }
    }
    let mut orphans: Vec<String> = Vec::new();
    let mut arrangement_lines: Vec<(String, Vec<(usize, String)>)> = Vec::new();
    for section in document.sections() {
        let class = record_class_of(&section.name);
        if !matches!(
            class,
            Some(RecordClass::HiveMember | RecordClass::HiveArrangement)
        ) {
            continue;
        }
        let Some((hive_id, child_id)) = child_ids(&section.name) else {
            sink.problem(section, StartProblem::BadName);
            continue;
        };
        let Some((_, hive)) = hives.iter_mut().find(|(_, hive)| hive.id == hive_id) else {
            if !orphans.contains(&hive_id) {
                sink.problem(
                    section,
                    StartProblem::OrphanStep {
                        routine: format!("hive.{hive_id}"),
                    },
                );
                orphans.push(hive_id);
            }
            continue;
        };
        if class == Some(RecordClass::HiveMember) {
            hive.members
                .push(read_member(section, &child_id, &mut sink));
        } else {
            let members: Vec<String> = hive_member_ids(document, &hive_id);
            let arrangement = read_arrangement(section, &child_id, &members, screens, &mut sink);
            if !arrangement.usable {
                hive.unreadable_arrangements.push(section.line_number);
            }
            hive.arrangements.push(arrangement);
            match arrangement_lines.iter_mut().find(|(id, _)| *id == hive_id) {
                Some((_, lines)) => lines.push((section.line_number, section.name.clone())),
                None => arrangement_lines
                    .push((hive_id, vec![(section.line_number, section.name.clone())])),
            }
        }
    }
    for span in document.spans() {
        let faulted_arrangement = span.health == RecordHealth::Faulted
            && record_class_of(&span.name) == Some(RecordClass::HiveArrangement);
        let Some((hive_id, _)) = child_ids(&span.name).filter(|_| faulted_arrangement) else {
            continue;
        };
        if let Some((_, hive)) = hives.iter_mut().find(|(_, hive)| hive.id == hive_id) {
            hive.unreadable_arrangements.push(span.header_line);
        }
    }
    for (_, hive) in &mut hives {
        hive.members
            .sort_by_key(|member| member.order.unwrap_or(u32::MAX));
        let lines = arrangement_lines
            .iter()
            .find(|(id, _)| *id == hive.id)
            .map(|(_, lines)| lines.as_slice())
            .unwrap_or_default();
        set_aside_repeats(&mut hive.arrangements, lines, &mut sink);
        settle_lead(hive, &mut sink);
    }
    hives.sort_by_key(|(order, _)| order.unwrap_or(u32::MAX));
    hives.into_iter().map(|(_, hive)| hive).collect()
}

/// The hive and child ids a member's or arrangement's header names.
fn child_ids(name: &str) -> Option<(String, String)> {
    let mut parts = name.split('.');
    let (_, hive, child, None) = (parts.next()?, parts.next()?, parts.next()?, parts.next()) else {
        return None;
    };
    (is_record_id(hive) && is_record_id(child))
        .then(|| (hive.to_ascii_lowercase(), child.to_ascii_lowercase()))
}

/// The ids of every member record the hive `hive` holds, of any health.
fn hive_member_ids(document: &IniDocument, hive: &str) -> Vec<String> {
    document
        .spans()
        .iter()
        .filter(|span| record_class_of(&span.name) == Some(RecordClass::HiveMember))
        .filter_map(|span| child_ids(&span.name))
        .filter(|(parent, _)| parent == hive)
        .map(|(_, member)| member)
        .collect()
}

fn read_hive(
    section: &IniSection,
    routines: &[RoutineRecord],
    sink: &mut StartRecordSink<'_>,
) -> Option<(Option<u32>, HiveRecord)> {
    report_record_keys(section, &HIVE_KEYS, sink);
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    let order = read_order(section, sink);
    let diagnostics = &mut *sink.diagnostics;
    let mode = read_value(
        section,
        "mode",
        HiveMode::parse,
        "the [hives] default_mode",
        diagnostics,
    )
    .map(|(mode, _)| mode);
    let reopen = read_value(
        section,
        "reopen",
        parse_bool,
        "on when it names a rebuild routine",
        diagnostics,
    )
    .map(|(reopen, _)| reopen);
    let hotkey = read_value(section, "hotkey", HotkeySetting::parse, "none", diagnostics)
        .map_or(HotkeySetting::Off, |(hotkey, _)| hotkey);
    let rebuild = non_empty_value(section, "rebuild").and_then(|value| {
        let routine = value
            .split_once('.')
            .filter(|(class, _)| class.eq_ignore_ascii_case("routine"))
            .map(|(_, id)| id.to_ascii_lowercase())
            .filter(|id| {
                routines
                    .iter()
                    .any(|routine| routine.id == *id && routine.usable)
            });
        if routine.is_none() {
            sink.problem(
                section,
                StartProblem::Dangling {
                    key: "rebuild",
                    value: value.clone(),
                },
            );
        }
        routine
    });
    Some((
        order,
        HiveRecord {
            id: id.to_ascii_lowercase(),
            name: non_empty_value(section, "name"),
            appearance: TileAppearance::read(section),
            mode,
            lead: non_empty_value(section, "lead").map(|lead| lead.to_ascii_lowercase()),
            rebuild,
            reopen,
            hotkey,
            members: Vec::new(),
            arrangements: Vec::new(),
            unreadable_arrangements: Vec::new(),
            line_number: section.line_number,
        },
    ))
}

/// A `lead` naming no member of the hive is reported and falls back to the
/// first usable member.
fn settle_lead(hive: &mut HiveRecord, sink: &mut StartRecordSink<'_>) {
    let Some(lead) = hive.lead.clone() else {
        return;
    };
    if !hive.members.iter().any(|member| member.id == lead) {
        sink.problem_at(
            hive.line_number,
            &hive.record_name(),
            StartProblem::Dangling {
                key: "lead",
                value: lead,
            },
        );
        hive.lead = None;
    }
}
