//! Which window is a routine step's, as written, and what the step does when
//! its app is already open: the matcher's clauses (each must match), and the
//! title rule with its title, compared trimmed and in lower case.

/// The longest title a matcher compares.
const LONGEST_TITLE: usize = 260;

/// What a step does when a window of its app is already open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfOpen {
    /// Place the open window, and launch nothing.
    Use,
    /// Launch anyway.
    Another,
    /// End the step.
    Skip,
}

/// Parse a step's `if_open`.
pub fn parse_if_open(value: &str) -> Result<IfOpen, &'static str> {
    [
        ("use", IfOpen::Use),
        ("another", IfOpen::Another),
        ("skip", IfOpen::Skip),
    ]
    .into_iter()
    .find(|(token, _)| value.eq_ignore_ascii_case(token))
    .map(|(_, if_open)| if_open)
    .ok_or("use, another, or skip")
}

// ###########
// # Matcher #
// ###########

/// How a matcher compares a window's title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TitleRule {
    Any,
    Contains(String),
    StartsWith(String),
    Exactly(String),
}

/// Parse `title_rule` with its `title`: the title is required unless the rule
/// is `any`, and at most 260 characters.
pub fn parse_title_rule(rule: &str, title: Option<&str>) -> Result<TitleRule, &'static str> {
    const EXPECTED: &str = "any, contains, starts_with, or exactly, with a title";
    let lower = rule.to_ascii_lowercase();
    if lower == "any" {
        return Ok(TitleRule::Any);
    }
    let title = title
        .filter(|title| !title.trim().is_empty() && title.chars().count() <= LONGEST_TITLE)
        .ok_or(EXPECTED)?
        .to_owned();
    match lower.as_str() {
        "contains" => Ok(TitleRule::Contains(title)),
        "starts_with" => Ok(TitleRule::StartsWith(title)),
        "exactly" => Ok(TitleRule::Exactly(title)),
        _ => Err(EXPECTED),
    }
}

/// Parse `match_process`: a file name, never a path.
pub fn parse_process_name(value: &str) -> Result<String, &'static str> {
    (!value.contains(['\\', '/']))
        .then(|| value.to_owned())
        .ok_or("a program's file name, such as code.exe")
}

/// What counts as a step's window: every clause written must match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowMatcher {
    pub app_user_model_id: Option<String>,
    pub process: Option<String>,
    pub process_path: Option<String>,
    pub class: Option<String>,
    pub explorer_folder: Option<String>,
    pub title: Option<TitleRule>,
}

impl WindowMatcher {
    /// Whether a clause names the window's app, so no identity is derived
    /// from the step's target.
    pub fn names_identity(&self) -> bool {
        self.app_user_model_id.is_some()
            || self.process.is_some()
            || self.process_path.is_some()
            || self.explorer_folder.is_some()
    }

    /// Whether no clause is written.
    pub fn is_empty(&self) -> bool {
        *self == WindowMatcher::default()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TitleRule, parse_title_rule};

    #[test]
    fn a_title_rule_needs_its_title_unless_it_is_any() {
        assert_eq!(parse_title_rule("any", None), Ok(TitleRule::Any));
        assert!(parse_title_rule("contains", None).is_err());
        assert!(parse_title_rule("contains", Some("  ")).is_err());
        assert_eq!(
            parse_title_rule("Exactly", Some("Notes")),
            Ok(TitleRule::Exactly("Notes".to_owned()))
        );
        let long = "x".repeat(261);
        assert!(parse_title_rule("starts_with", Some(&long)).is_err());
        assert!(parse_title_rule("sometimes", Some("x")).is_err());
    }
}
