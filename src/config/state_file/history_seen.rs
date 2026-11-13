//! `[history]` in `state.ini`: `last_opened`, the instant the person last
//! opened the modules' history from the bar (a UTC instant such as
//! `2026-11-13T09:00:00Z`). The History element's dot lights for what was
//! made after it. A value that does not read is no value: every entry then
//! counts as unseen. Written only when the person opens the history.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::settings::StoreOperation;
use super::{format_instant, parse_instant};

const SECTION_HISTORY: &str = "history";
const KEY_LAST_OPENED: &str = "last_opened";

/// What `[history]` holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistorySeen {
    /// When the history was last opened, in seconds since 1970 UTC.
    pub last_opened: Option<i64>,
}

impl HistorySeen {
    pub(super) fn from_document(document: &IniDocument) -> HistorySeen {
        let last_opened = document
            .section(SECTION_HISTORY)
            .and_then(|section| section.entry(KEY_LAST_OPENED))
            .and_then(|entry| parse_instant(&entry.value));
        HistorySeen { last_opened }
    }

    /// Whether something made at `newest` (the newest `created` of the
    /// history, in seconds since 1970 UTC; `None` for an empty history) is
    /// unseen: made after the history was last opened, or never opened.
    pub fn lights_for(self, newest: Option<i64>) -> bool {
        match (newest, self.last_opened) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(newest), Some(opened)) => newest > opened,
        }
    }
}

/// Write `seen` as `[history]` into the `state.ini` at `path`, keeping every
/// other line.
pub fn save_history_seen(path: &Path, seen: HistorySeen) -> Result<(), String> {
    let Some(instant) = seen.last_opened.and_then(format_instant) else {
        return Err("the instant is outside the years a state file can write".to_owned());
    };
    super::save_state_operations(
        path,
        &[StoreOperation::SetKey {
            section: SECTION_HISTORY.to_owned(),
            key: KEY_LAST_OPENED.to_owned(),
            value: instant,
        }],
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HistorySeen, save_history_seen};
    use crate::config::load_state;
    use crate::config::scratch::ScratchDirectory;

    const NOON: i64 = 1_794_560_400;

    #[test]
    fn the_dot_lights_only_for_what_was_made_after_the_history_was_opened() {
        let opened = HistorySeen { last_opened: Some(NOON) };
        assert!(opened.lights_for(Some(NOON + 1)));
        assert!(!opened.lights_for(Some(NOON)), "made in the second it was opened");
        assert!(!opened.lights_for(Some(NOON - 60)));
        assert!(!opened.lights_for(None), "an empty history has nothing new");
        let never = HistorySeen::default();
        assert!(never.lights_for(Some(0)), "never opened: everything is unseen");
        assert!(!never.lights_for(None));
    }

    #[test]
    fn the_instant_is_written_and_read_back_keeping_the_other_sections() {
        let folder = ScratchDirectory::new("history_seen");
        let path = folder.path.join("state.ini");
        folder.write("state.ini", b"; mine\r\n[notices]\r\nnew_screen = shown\r\n[history]\r\nlast_opened = 2020-01-01T00:00:00Z\r\n");
        assert_eq!(load_state(Some(&path)).history_seen.last_opened, Some(1_577_836_800));
        save_history_seen(&path, HistorySeen { last_opened: Some(NOON) }).expect("saved");
        let state = load_state(Some(&path));
        assert_eq!(state.history_seen.last_opened, Some(NOON));
        assert!(state.dismissed("new_screen"), "the other sections stay");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.starts_with("; mine\r\n") && text.contains("last_opened = 2026-11-13T"), "{text}");
    }

    #[test]
    fn a_value_that_does_not_read_counts_as_never_opened_and_an_absent_one_too() {
        let folder = ScratchDirectory::new("history_seen_broken");
        let path = folder.write("state.ini", b"[history]\r\nlast_opened = yesterday\r\n");
        assert_eq!(load_state(Some(&path)).history_seen, HistorySeen::default());
        assert_eq!(load_state(Some(&folder.path.join("missing.ini"))).history_seen, HistorySeen::default());
    }
}
