//! A hive's members: `[hive_member.<hive>.<member>]` records, each the rule
//! that finds a window (a conjunction of matcher clauses, never a handle) and
//! the installed app it opens as when it is closed, with the name the person
//! may give it, which is never cut on reading. A member fails alone: one
//! whose matcher cannot be read, or that names no app, arranges nothing and
//! is kept in the file, while the rest of its hive works.

// -- Crate Imports --
use crate::config::ini::IniSection;
use crate::config::start::{
    StartProblem, StartRecordSink, TileTarget, TitleRule, WindowMatcher, read_matcher, read_order,
    report_record_keys,
};
use crate::config::values::non_empty_value;

/// The keys a member knows besides the shared icon keys.
pub(in crate::config) const MEMBER_KEYS: [&str; 10] = [
    "order",
    "name",
    "app",
    "match_aumid",
    "match_process",
    "match_process_path",
    "match_class",
    "match_explorer_folder",
    "title_rule",
    "title",
];

/// What an unreadable clause leaves.
const NOT_USED: &str = "the member is not used";

/// One member of a hive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveMember {
    /// The member's id in lower case, unique within its hive.
    pub id: String,
    pub order: Option<u32>,
    /// The name the person gave it, trimmed; never empty, never used to
    /// find a window.
    pub name: Option<String>,
    /// The All apps entry it opens as when closed, by parsing name.
    pub app: Option<String>,
    /// `None` when a clause could not be read, or no clause names the app:
    /// the member is not used.
    pub matcher: Option<WindowMatcher>,
    pub(in crate::config) line_number: usize,
}

impl HiveMember {
    /// Whether the member arranges anything.
    pub fn is_usable(&self) -> bool {
        self.matcher.is_some()
    }

    /// How specific its matcher is, most first: an Explorer folder or an
    /// exact title, then a title start, then a title part, then any title.
    /// A broad member never takes the window a precise one needs.
    pub fn specificity(&self) -> u8 {
        let Some(matcher) = &self.matcher else {
            return u8::MAX;
        };
        match (&matcher.explorer_folder, &matcher.title) {
            (Some(_), _) | (_, Some(TitleRule::Exactly(_))) => 0,
            (_, Some(TitleRule::StartsWith(_))) => 1,
            (_, Some(TitleRule::Contains(_))) => 2,
            _ => 3,
        }
    }
}

/// Read one member, its id the last part of its header.
pub(in crate::config) fn read_member(
    section: &IniSection,
    id: &str,
    sink: &mut StartRecordSink<'_>,
) -> HiveMember {
    report_record_keys(section, &MEMBER_KEYS, sink);
    let order = read_order(section, sink);
    let app = non_empty_value(section, "app").and_then(|value| match TileTarget::parse(&value) {
        Ok(TileTarget::App(name)) => Some(name),
        _ => {
            sink.problem(
                section,
                StartProblem::StepKeyIgnored {
                    key: "app".to_owned(),
                    why: "a member's app is an app: entry",
                },
            );
            None
        }
    });
    let matcher = read_matcher(section, NOT_USED, sink);
    let matcher = match matcher {
        Some(matcher) if !matcher.names_identity() => {
            sink.problem(section, StartProblem::MemberWithoutApp);
            None
        }
        matcher => matcher,
    };
    HiveMember {
        id: id.to_ascii_lowercase(),
        order,
        name: non_empty_value(section, "name").map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()),
        app,
        matcher,
        line_number: section.line_number,
    }
}
