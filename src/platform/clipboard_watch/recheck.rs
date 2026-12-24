//! Asking again whether a capture may be kept, once it has left the queue:
//! the rules may change between its reading and its writing. A capture carries
//! where it comes from for this, and never says it.

// -- Crate Imports --
use super::owner::Origin;
use super::read::Capture;
use super::rules::{WatchRules, decide};
use super::source::ClipboardFormat;

/// What a capture is judged by, without its content.
pub struct CaptureMark {
    origin: Origin,
    formats: Vec<ClipboardFormat>,
}

impl Capture {
    /// What `rules` allow of it now, `None` for nothing.
    pub fn allowed_by(self, rules: &WatchRules) -> Option<Capture> {
        let set = decide(rules, false, &self.origin)?;
        self.within(set)
    }

    pub fn mark(&self) -> CaptureMark {
        CaptureMark { origin: self.origin.clone(), formats: self.formats.iter().map(|read| read.format).collect() }
    }

    /// This capture as if the program at `path` had made it.
    #[cfg(test)]
    pub fn made_by(mut self, path: &str) -> Capture {
        self.origin.owners = vec![super::owner::Owner { window: 1, process: 1, program: Some(path.to_owned()) }];
        self
    }
}

impl CaptureMark {
    /// Whether `rules` still allow everything that was read.
    pub fn is_allowed_by(&self, rules: &WatchRules) -> bool {
        decide(rules, false, &self.origin).is_some_and(|set| self.formats.iter().all(|format| set.allows(*format)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Capture, WatchRules};
    use crate::platform::clipboard_watch::read::CapturedFormat;
    use crate::platform::clipboard_watch::source::ClipboardFormat::{Html, Text};

    #[test]
    fn a_capture_taken_already_follows_a_new_exclusion_a_pause_and_a_dropped_kind() {
        let read = |format| CapturedFormat { format, bytes: vec![1; 4] };
        let capture = || {
            Capture { formats: vec![read(Text), read(Html)], ..Capture::default() }.made_by(r"C:\Vault\Vault.exe")
        };
        let rich = WatchRules { keep_rich: true, ..WatchRules::default() };
        let mark = capture().mark();
        assert_eq!(capture().allowed_by(&rich).map(|kept| kept.formats.len()), Some(2));
        assert!(mark.is_allowed_by(&rich));
        assert_eq!(capture().allowed_by(&WatchRules::default()).map(|kept| kept.formats.len()), Some(1));
        assert!(!mark.is_allowed_by(&WatchRules::default()));
        let excluded = WatchRules { excluded: vec!["vault.exe".to_owned()], ..rich.clone() };
        for rules in [excluded, WatchRules { paused: true, ..rich }] {
            assert!(capture().allowed_by(&rules).is_none() && !mark.is_allowed_by(&rules));
        }
        assert!(!format!("{:?}", capture()).contains("Vault"), "where it comes from is never said");
    }
}
