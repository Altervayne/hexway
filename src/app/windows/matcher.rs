//! Which window is a routine step's. Every written clause must match: a
//! matcher is a conjunction, and the order clauses are listed in is only the
//! order they are checked. When no clause names the window's app, the step's
//! target names it instead (the AppUserModelID it opens, the program it runs,
//! the folder it shows, or the process its launch started), any one of which
//! will do; a step whose target names nothing takes any new window. Class and
//! title clauses always apply. Pure: the facts come in as plain text.

// -- Crate Imports --
use crate::config::{TitleRule, WindowMatcher};

/// What the step's target says its window belongs to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct DerivedIdentity {
    pub(in crate::app) app_user_model_id: Option<String>,
    /// A full image path, `%VAR%` already expanded.
    pub(in crate::app) image_path: Option<String>,
    /// An image file name.
    pub(in crate::app) process_name: Option<String>,
    pub(in crate::app) explorer_folder: Option<String>,
}

impl DerivedIdentity {
    fn is_empty(&self) -> bool {
        *self == DerivedIdentity::default()
    }
}

/// A step's matcher as it runs: the written clauses, `%VAR%` expanded, and
/// the identity the target gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct StepMatcher {
    pub(in crate::app) written: WindowMatcher,
    pub(in crate::app) derived: DerivedIdentity,
}

/// What is known of one window.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct WindowFacts<'facts> {
    pub(in crate::app) app_user_model_id: Option<&'facts str>,
    /// The image path of its app's process: for a Store app's frame, the
    /// app it hosts.
    pub(in crate::app) image_path: &'facts str,
    pub(in crate::app) class: &'facts str,
    pub(in crate::app) title: &'facts str,
    pub(in crate::app) explorer_folder: Option<&'facts str>,
    pub(in crate::app) process_id: u32,
}

impl StepMatcher {
    /// Whether nothing at all says which window is the step's.
    pub(in crate::app) fn is_empty(&self) -> bool {
        self.written.is_empty() && self.derived.is_empty()
    }

    /// Whether `facts` names the step's app, title aside: the written
    /// identity clauses, else the derived identity, or `launched`, the
    /// process the step's launch started.
    pub(in crate::app) fn names_app(&self, facts: &WindowFacts<'_>, launched: Option<u32>) -> bool {
        let written = &self.written;
        if written.names_identity() {
            return clause(
                &written.app_user_model_id,
                facts.app_user_model_id,
                same_text,
            ) && clause(
                &written.process,
                Some(file_name(facts.image_path)),
                same_text,
            ) && clause(&written.process_path, Some(facts.image_path), same_path)
                && clause(&written.explorer_folder, facts.explorer_folder, same_path);
        }
        let derived = &self.derived;
        if derived.is_empty() && launched.is_none() {
            return true;
        }
        let one =
            |wanted: &Option<String>, found: Option<&str>, compare: fn(&str, &str) -> bool| {
                wanted
                    .as_deref()
                    .zip(found)
                    .is_some_and(|(wanted, found)| compare(wanted, found))
            };
        launched == Some(facts.process_id)
            || one(
                &derived.app_user_model_id,
                facts.app_user_model_id,
                same_text,
            )
            || one(&derived.image_path, Some(facts.image_path), same_path)
            || one(
                &derived.process_name,
                Some(file_name(facts.image_path)),
                same_text,
            )
            || one(&derived.explorer_folder, facts.explorer_folder, same_path)
    }

    /// Whether `facts` is the step's window.
    pub(in crate::app) fn matches(&self, facts: &WindowFacts<'_>, launched: Option<u32>) -> bool {
        self.names_app(facts, launched)
            && clause(&self.written.class, Some(facts.class), same_text)
            && self
                .written
                .title
                .as_ref()
                .is_none_or(|rule| title_matches(rule, facts.title))
    }
}

/// Whether a waiting step may take a window first seen as `serial`, of
/// `process`: one that appeared after the wait began (past `since`), or one
/// of the process the step launched. A window that was already open is never
/// taken because the person brought it forward.
pub(in crate::app) fn adopts(serial: u64, since: u64, process: u32, launched: Option<u32>) -> bool {
    serial > since || launched == Some(process)
}

/// A written clause: absent matches anything; present needs a fact that
/// compares equal.
fn clause(wanted: &Option<String>, found: Option<&str>, compare: fn(&str, &str) -> bool) -> bool {
    match wanted {
        None => true,
        Some(wanted) => found.is_some_and(|found| compare(wanted, found)),
    }
}

fn same_text(first: &str, second: &str) -> bool {
    first.eq_ignore_ascii_case(second)
}

/// Paths compare with `/` read as `\`, a trailing `\` ignored, and case
/// ignored.
fn same_path(first: &str, second: &str) -> bool {
    let normal = |path: &str| {
        path.trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    normal(first) == normal(second)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Both sides trimmed, control characters dropped, compared in lower case.
fn title_matches(rule: &TitleRule, title: &str) -> bool {
    let normal = |text: &str| {
        text.chars()
            .filter(|character| !character.is_control())
            .collect::<String>()
            .trim()
            .to_lowercase()
    };
    let title = normal(title);
    match rule {
        TitleRule::Any => true,
        TitleRule::Contains(wanted) => title.contains(&normal(wanted)),
        TitleRule::StartsWith(wanted) => title.starts_with(&normal(wanted)),
        TitleRule::Exactly(wanted) => title == normal(wanted),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DerivedIdentity, StepMatcher, WindowFacts, adopts};
    use crate::config::{TitleRule, WindowMatcher};

    fn facts<'facts>(image_path: &'facts str, title: &'facts str) -> WindowFacts<'facts> {
        WindowFacts {
            app_user_model_id: None,
            image_path,
            class: "Notepad",
            title,
            explorer_folder: None,
            process_id: 40,
        }
    }

    const NOTEPAD: &str = "C:\\Windows\\System32\\notepad.exe";

    #[test]
    fn a_wait_takes_only_new_windows_or_the_launched_process_ones() {
        assert!(adopts(11, 10, 40, None), "appeared during the wait");
        assert!(
            !adopts(10, 10, 40, None),
            "open before, brought forward: never"
        );
        assert!(!adopts(3, 10, 40, Some(41)));
        assert!(adopts(3, 10, 40, Some(40)), "the process the step started");
    }

    #[test]
    fn a_class_clause_and_an_exact_title_must_hold_too() {
        let console = StepMatcher {
            written: WindowMatcher {
                class: Some("consolewindowclass".to_owned()),
                title: Some(TitleRule::Exactly("Build".to_owned())),
                ..WindowMatcher::default()
            },
            derived: DerivedIdentity::default(),
        };
        let mut facts = facts(NOTEPAD, " build ");
        assert!(!console.matches(&facts, None), "the class is Notepad's");
        facts.class = "ConsoleWindowClass";
        assert!(console.matches(&facts, None));
        facts.title = "Build 2";
        assert!(!console.matches(&facts, None), "exactly is not contains");
    }

    #[test]
    fn every_written_clause_must_match() {
        let matcher = StepMatcher {
            written: WindowMatcher {
                process: Some("NOTEPAD.EXE".to_owned()),
                title: Some(TitleRule::Contains("report".to_owned())),
                ..WindowMatcher::default()
            },
            derived: DerivedIdentity::default(),
        };
        assert!(matcher.matches(&facts(NOTEPAD, "Report.txt - Notepad"), None));
        assert!(!matcher.matches(&facts(NOTEPAD, "Untitled - Notepad"), None));
        assert!(!matcher.matches(&facts("C:\\x\\code.exe", "report"), None));
    }

    #[test]
    fn a_written_identity_replaces_the_derived_one_and_a_title_never_does() {
        let derived = DerivedIdentity {
            process_name: Some("code.exe".to_owned()),
            ..DerivedIdentity::default()
        };
        let written_title = StepMatcher {
            written: WindowMatcher {
                title: Some(TitleRule::StartsWith("notes".to_owned())),
                ..WindowMatcher::default()
            },
            derived: derived.clone(),
        };
        assert!(
            !written_title.matches(&facts(NOTEPAD, "Notes"), None),
            "a title alone never broadens past the target's app"
        );
        let written_identity = StepMatcher {
            written: WindowMatcher {
                process_path: Some("c:/windows/system32/NOTEPAD.exe".to_owned()),
                ..WindowMatcher::default()
            },
            derived,
        };
        assert!(written_identity.matches(&facts(NOTEPAD, "Notes"), None));
    }

    #[test]
    fn any_one_derived_fact_or_the_launched_process_names_the_app() {
        let matcher = StepMatcher {
            written: WindowMatcher::default(),
            derived: DerivedIdentity {
                image_path: Some("C:\\Apps\\Tool\\tool.exe".to_owned()),
                ..DerivedIdentity::default()
            },
        };
        assert!(!matcher.matches(&facts(NOTEPAD, "x"), None));
        assert!(matcher.matches(&facts(NOTEPAD, "x"), Some(40)));
        assert!(matcher.matches(&facts("c:\\apps\\tool\\TOOL.EXE", "x"), None));
    }

    #[test]
    fn a_step_naming_nothing_takes_any_window_and_folders_compare_as_paths() {
        assert!(StepMatcher::default().matches(&facts(NOTEPAD, "x"), None));
        let folder = StepMatcher {
            written: WindowMatcher::default(),
            derived: DerivedIdentity {
                explorer_folder: Some("C:\\Users\\me\\Projects\\".to_owned()),
                ..DerivedIdentity::default()
            },
        };
        let mut explorer = facts("C:\\Windows\\explorer.exe", "Projects");
        explorer.explorer_folder = Some("C:\\Users\\me\\Archive\\Projects");
        assert!(!folder.matches(&explorer, None), "same name, other folder");
        explorer.explorer_folder = Some("c:\\users\\me\\projects");
        assert!(folder.matches(&explorer, None));
    }
}
