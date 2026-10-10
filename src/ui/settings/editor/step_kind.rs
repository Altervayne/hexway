//! What a step is, read from its keys as written: opening a path, a link or
//! an app, running a program, a quick command, a Hexway action, a hive, or a
//! wait. What each kind opens decides whether the step has window fields.

// -- Crate Imports --
use crate::config::RecordKeys;

/// A step's kind, as the editor shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum StepKind {
    OpenPath,
    OpenLink,
    OpenApp,
    Run,
    Command,
    Action,
    Hive,
    Wait,
    /// A kind this build does not edit.
    Unknown,
}

/// The kind `keys` describe.
pub(in crate::ui) fn step_kind(keys: &RecordKeys) -> StepKind {
    let kind = keys.value("kind").unwrap_or_default().to_ascii_lowercase();
    let target = keys
        .value("target")
        .unwrap_or_default()
        .to_ascii_lowercase();
    match kind.as_str() {
        "open" if target.starts_with("app:") => StepKind::OpenApp,
        "open" if target.starts_with("url:") => StepKind::OpenLink,
        "open" => StepKind::OpenPath,
        "run" => StepKind::Run,
        "command" => StepKind::Command,
        "action" => StepKind::Action,
        "hive" => StepKind::Hive,
        "wait" => StepKind::Wait,
        _ => StepKind::Unknown,
    }
}

impl StepKind {
    /// Whether a window can come of the step: what opens something, but a
    /// program run hidden.
    pub(in crate::ui) fn opens_window(self, keys: &RecordKeys) -> bool {
        match self {
            StepKind::OpenPath | StepKind::OpenLink | StepKind::OpenApp => true,
            StepKind::Run => !keys
                .value("window")
                .is_some_and(|window| window.eq_ignore_ascii_case("hidden")),
            _ => false,
        }
    }

    /// Whether it waits for its window when `wait` is not written: an app or
    /// a path opened, a program run in sight.
    pub(in crate::ui) fn waits_by_default(self, keys: &RecordKeys) -> bool {
        matches!(self, StepKind::OpenPath | StepKind::OpenApp)
            || (self == StepKind::Run && self.opens_window(keys))
    }
}

/// The value a target is written with, without its `path:`, `url:` or
/// `app:` prefix.
pub(in crate::ui) fn bare_target(keys: &RecordKeys) -> String {
    let target = keys.value("target").unwrap_or_default();
    for prefix in ["path:", "url:", "app:"] {
        if target.len() >= prefix.len() && target[..prefix.len()].eq_ignore_ascii_case(prefix) {
            return target[prefix.len()..].to_owned();
        }
    }
    target.to_owned()
}

/// A typed path or link as a target: a link when it names a scheme of the
/// web, else a path.
pub(in crate::ui) fn typed_target(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        format!("url:{text}")
    } else {
        format!("path:{text}")
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StepKind, bare_target, step_kind, typed_target};
    use crate::config::RecordKeys;

    fn keys(pairs: &[(&str, &str)]) -> RecordKeys {
        RecordKeys {
            keys: pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            ..RecordKeys::default()
        }
    }

    #[test]
    fn a_step_reads_as_the_kind_its_keys_say() {
        assert_eq!(
            step_kind(&keys(&[("kind", "open"), ("target", "app:x")])),
            StepKind::OpenApp
        );
        assert_eq!(
            step_kind(&keys(&[("kind", "OPEN"), ("target", "url:x")])),
            StepKind::OpenLink
        );
        assert_eq!(
            step_kind(&keys(&[("kind", "open"), ("target", "path:x")])),
            StepKind::OpenPath
        );
        assert_eq!(step_kind(&keys(&[("kind", "dance")])), StepKind::Unknown);
    }

    #[test]
    fn a_hidden_run_has_no_window_and_a_link_does_not_wait_by_default() {
        let hidden = keys(&[("kind", "run"), ("window", "hidden")]);
        assert!(!StepKind::Run.opens_window(&hidden));
        let link = keys(&[("kind", "open"), ("target", "url:https://x")]);
        assert!(StepKind::OpenLink.opens_window(&link));
        assert!(!StepKind::OpenLink.waits_by_default(&link));
    }

    #[test]
    fn a_typed_target_is_a_link_only_for_the_web() {
        assert_eq!(typed_target("https://a.b"), "url:https://a.b");
        assert_eq!(typed_target("F:\\Dev"), "path:F:\\Dev");
        assert_eq!(bare_target(&keys(&[("target", "PATH:F:\\Dev")])), "F:\\Dev");
    }
}
