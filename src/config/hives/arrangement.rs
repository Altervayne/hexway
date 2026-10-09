//! A hive's arrangements: `[hive_arrangement.<hive>.<arrangement>]` records,
//! one per screen setup, each placing the hive's members as fractions of a
//! screen's work area with their state and stacking rank. A placement is used
//! only whole: its screen in the setup and its rect readable. Which
//! arrangement a click uses is chosen from the screens connected now, and
//! never written.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::start::{
    PlacementRect, StartProblem, StartRecordSink, is_record_id, parse_rect,
};
use crate::config::values::read_value;

/// What an unreadable placement value leaves.
const PLACEMENT_DROPPED: &str = "that member is not placed";

// ##########
// # Record #
// ##########

/// Where one member goes in an arrangement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberPlacement {
    /// The member, by its id in its hive.
    pub member: String,
    /// The screen record, by its id in lower case.
    pub screen: String,
    pub rect: PlacementRect,
    pub maximized: bool,
    /// 1 is on top; `None` stacks after the ranked ones.
    pub rank: Option<u32>,
}

/// One arrangement of a hive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveArrangement {
    /// The arrangement's id in lower case.
    pub id: String,
    /// The screen records it was saved for, by id, lower case, sorted.
    pub setup: Vec<String>,
    /// When it was saved, as written.
    pub saved: Option<String>,
    pub placements: Vec<MemberPlacement>,
    /// False when its setup cannot be used, or an earlier arrangement of the
    /// hive holds the same screens.
    pub usable: bool,
}

impl HiveArrangement {
    /// The member's placement, if this arrangement places it.
    pub fn placement_of(&self, member: &str) -> Option<&MemberPlacement> {
        self.placements
            .iter()
            .find(|placement| placement.member == member)
    }

    /// The arrangement's section name under `hive`.
    pub fn record_name(&self, hive: &str) -> String {
        format!("hive_arrangement.{hive}.{}", self.id)
    }
}

// ###########
// # Reading #
// ###########

/// Read one arrangement of a hive whose members are `members`, against the
/// usable screen records `screens`.
pub(in crate::config) fn read_arrangement(
    section: &IniSection,
    id: &str,
    members: &[String],
    screens: &[String],
    sink: &mut StartRecordSink<'_>,
) -> HiveArrangement {
    let setup = read_setup(section, screens, sink);
    let saved = read_value(
        section,
        "saved",
        |value| {
            is_utc_stamp(value)
                .then(|| value.to_owned())
                .ok_or("a time such as 2026-10-07T09:12:44Z")
        },
        "no time",
        sink.diagnostics,
    )
    .map(|(value, _)| value);
    let mut placed_members: Vec<(String, usize)> = Vec::new();
    let mut strangers: Vec<String> = Vec::new();
    for entry in section.entries() {
        let key = entry.key.to_ascii_lowercase();
        if key == "setup" || key == "saved" {
            continue;
        }
        let Some(member) = placement_member(&key) else {
            sink.unknown_key(section, entry);
            continue;
        };
        if members.contains(&member) {
            if !placed_members.iter().any(|(known, _)| *known == member) {
                placed_members.push((member, entry.line_number));
            }
        } else if !strangers.contains(&member) {
            sink.problem_at(
                entry.line_number,
                &section.name,
                StartProblem::Dangling {
                    key: "member",
                    value: format!("member.{member}"),
                },
            );
            strangers.push(member);
        }
    }
    let placements = placed_members
        .into_iter()
        .filter_map(|(member, line)| read_placement(section, &member, line, setup.as_deref(), sink))
        .collect();
    HiveArrangement {
        id: id.to_ascii_lowercase(),
        usable: setup.is_some(),
        setup: setup.unwrap_or_default(),
        saved,
        placements,
    }
}

/// The member a `member.<m>.<field>` key places, lower case.
fn placement_member(key: &str) -> Option<String> {
    let rest = key.strip_prefix("member.")?;
    let (member, field) = rest.rsplit_once('.')?;
    let known = matches!(field, "screen" | "rect" | "state" | "rank");
    (known && is_record_id(member)).then(|| member.to_owned())
}

/// `setup`: every screen record it names must be a usable one.
fn read_setup(
    section: &IniSection,
    screens: &[String],
    sink: &mut StartRecordSink<'_>,
) -> Option<Vec<String>> {
    let parsed = read_value(
        section,
        "setup",
        |value| {
            let mut ids: Vec<String> = Vec::new();
            for part in value.split(',').map(str::trim) {
                let id = part
                    .split_once('.')
                    .filter(|(class, id)| class.eq_ignore_ascii_case("screen") && is_record_id(id))
                    .map(|(_, id)| id.to_ascii_lowercase())
                    .ok_or("screen records, such as screen.3fa2c1d0, screen.9d8e7f60")?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            ids.sort();
            Ok(ids)
        },
        "the arrangement is not used",
        sink.diagnostics,
    );
    let Some((ids, entry)) = parsed else {
        if section
            .entry("setup")
            .is_none_or(|entry| entry.value.is_empty())
        {
            sink.problem(section, StartProblem::MissingKey { key: "setup" });
        }
        return None;
    };
    if let Some(missing) = ids.iter().find(|id| !screens.contains(id)) {
        sink.problem_at(
            entry.line_number,
            &section.name,
            StartProblem::Dangling {
                key: "setup",
                value: format!("screen.{missing}"),
            },
        );
        return None;
    }
    Some(ids)
}

/// A member's placement, when its screen and rect read.
fn read_placement(
    section: &IniSection,
    member: &str,
    line: usize,
    setup: Option<&[String]>,
    sink: &mut StartRecordSink<'_>,
) -> Option<MemberPlacement> {
    let key = |field: &str| format!("member.{member}.{field}");
    let written = |field: &str| {
        section
            .entry(&key(field))
            .is_some_and(|entry| !entry.value.is_empty())
    };
    if !written("screen") || !written("rect") {
        sink.problem_at(
            line,
            &section.name,
            StartProblem::StepKeyIgnored {
                key: format!("member.{member}"),
                why: "a placement needs both its screen and its rect",
            },
        );
        return None;
    }
    let diagnostics: &mut Vec<Diagnostic> = sink.diagnostics;
    let screen = read_value(
        section,
        &key("screen"),
        |value| {
            value
                .split_once('.')
                .filter(|(class, id)| class.eq_ignore_ascii_case("screen") && is_record_id(id))
                .map(|(_, id)| id.to_ascii_lowercase())
                .filter(|id| setup.is_none_or(|setup| setup.contains(id)))
                .ok_or("one of the arrangement's screens")
        },
        PLACEMENT_DROPPED,
        diagnostics,
    );
    let rect = read_value(
        section,
        &key("rect"),
        parse_rect,
        PLACEMENT_DROPPED,
        diagnostics,
    );
    let maximized = read_value(
        section,
        &key("state"),
        |value| match value.to_ascii_lowercase().as_str() {
            "normal" => Ok(false),
            "maximized" => Ok(true),
            _ => Err("normal or maximized"),
        },
        "normal",
        diagnostics,
    )
    .is_some_and(|(maximized, _)| maximized);
    let rank = read_value(
        section,
        &key("rank"),
        |value| {
            value
                .parse::<u32>()
                .ok()
                .filter(|rank| *rank >= 1)
                .ok_or("a whole number, 1 or more")
        },
        "after the ranked members",
        diagnostics,
    )
    .map(|(rank, _)| rank);
    Some(MemberPlacement {
        member: member.to_owned(),
        screen: screen?.0,
        rect: rect?.0,
        maximized,
        rank,
    })
}

/// Whether `value` reads `YYYY-MM-DDTHH:MM:SSZ`.
pub(in crate::config) fn is_utc_stamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    let shape = b"0000-00-00T00:00:00Z";
    bytes.len() == shape.len()
        && bytes.iter().zip(shape).all(|(byte, wanted)| match wanted {
            b'0' => byte.is_ascii_digit(),
            other => byte == other,
        })
}
