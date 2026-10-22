//! The tab each tab panel last showed, kept on this PC under `[open_tabs]`
//! of `state.ini`: one line per panel, `<panel id> = <tab id>`. It is state,
//! not intent: switching tabs is never an edit, never roams, and is written
//! at most once per close of Start, only when it changed, holding only the
//! panels that still exist. A line that names a tab that is gone, or cannot
//! be read, shows the panel's first tab.

// -- Crate Imports --
use super::save_state_planned;
use crate::config::ini::IniDocument;
use crate::config::settings::StoreOperation;
use crate::config::start::is_record_id;

const SECTION_OPEN_TABS: &str = "open_tabs";

/// Each panel's last tab, by the ids of their records, in lower case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenTabs {
    pub entries: Vec<(String, String)>,
}

impl OpenTabs {
    pub(super) fn from_document(document: &IniDocument) -> OpenTabs {
        let entries = document
            .section(SECTION_OPEN_TABS)
            .map(|section| {
                section
                    .entries()
                    .iter()
                    .map(|entry| (entry.key.trim().to_ascii_lowercase(), entry.value.trim().to_ascii_lowercase()))
                    .filter(|(panel, tab)| is_record_id(panel) && is_record_id(tab))
                    .collect()
            })
            .unwrap_or_default();
        OpenTabs { entries }
    }

    /// The tab the panel `panel` (its id) last showed.
    pub fn tab_of(&self, panel: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(held, _)| held.eq_ignore_ascii_case(panel))
            .map(|(_, tab)| tab.as_str())
    }
}

/// Write `open` as `[open_tabs]` in the `state.ini` at `path`: every line
/// it holds set, every other line of the section removed.
pub fn save_open_tabs(path: &std::path::Path, open: &OpenTabs) -> Result<(), String> {
    save_state_planned(path, |state| {
        let mut operations: Vec<StoreOperation> = state
            .open_tabs
            .entries
            .iter()
            .filter(|(panel, _)| open.tab_of(panel).is_none())
            .map(|(panel, _)| StoreOperation::RemoveKey {
                section: SECTION_OPEN_TABS.to_owned(),
                key: panel.clone(),
            })
            .collect();
        operations.extend(
            open.entries
                .iter()
                .filter(|(panel, tab)| state.open_tabs.tab_of(panel) != Some(tab.as_str()))
                .map(|(panel, tab)| StoreOperation::SetKey {
                    section: SECTION_OPEN_TABS.to_owned(),
                    key: panel.clone(),
                    value: tab.clone(),
                }),
        );
        operations
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpenTabs, save_open_tabs};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::state_file::load_state;

    #[test]
    fn the_open_tabs_are_written_pruned_and_read_back_keeping_other_lines() {
        let folder = ScratchDirectory::new("open_tabs");
        let path = folder.path.join("state.ini");
        folder.write(
            "state.ini",
            b"; mine\r\n[notices]\r\nnew_screen = shown\r\n[open_tabs]\r\ngone = t1\r\np1 = t1\r\nbad id = x\r\n",
        );
        let read = load_state(Some(&path)).open_tabs;
        assert_eq!(read.tab_of("P1"), Some("t1"));
        assert_eq!(read.tab_of("bad id"), None, "a line that cannot be read counts as absent");
        let open = OpenTabs {
            entries: vec![("p1".to_owned(), "t2".to_owned()), ("p2".to_owned(), "t9".to_owned())],
        };
        save_open_tabs(&path, &open).expect("saved");
        let state = load_state(Some(&path));
        assert_eq!(state.open_tabs.tab_of("p1"), Some("t2"));
        assert_eq!(state.open_tabs.tab_of("p2"), Some("t9"));
        assert_eq!(state.open_tabs.tab_of("gone"), None, "a panel no longer there is pruned");
        assert!(state.dismissed("new_screen"), "the other sections stay");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.starts_with("; mine\r\n"), "{text}");
    }
}
