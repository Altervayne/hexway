//! The one-time line that names the "After a capture" setting, said on the
//! status bar of the first Hexsnap editor that opens. It is chosen when the
//! editor is made, from what Hexsnap's state remembers and from whether an
//! editor of this run already carries it; it counts as shown once that editor
//! shows, and only then is the seen mark written, so an editor that failed to
//! open leaves no mark and the line comes again.

// -- Crate Imports --
use super::SnapEditors;
use crate::config::EditorState;

/// Where the line stands in this run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Introduction {
    /// The serial of the editor made with the line, until it shows.
    carrying: Option<u32>,
    /// The line was shown, and its mark asked for.
    shown: bool,
}

impl SnapEditors {
    /// Whether the editor about to be made carries the line: it is made by
    /// the capture's hand-off (the setting opened it, not a chip's Edit or
    /// the history), the state does not hold the mark, and no editor of this
    /// run carries or showed it.
    pub(super) fn introduction_due(&self, remembered: &EditorState, handed_off: bool) -> bool {
        handed_off && !remembered.introduced && !self.introduction.shown && self.introduction.carrying.is_none()
    }

    /// Editor `serial` was made with the line.
    pub(super) fn introduction_carried(&mut self, serial: u32) {
        self.introduction.carrying = Some(serial);
    }

    /// Editor `serial` shows. Whether it was the one carrying the line, which
    /// is now shown: the mark is to be written, once.
    pub(super) fn introduction_shown(&mut self, serial: u32) -> bool {
        if self.introduction.carrying != Some(serial) {
            return false;
        }
        self.introduction = Introduction { carrying: None, shown: true };
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SnapEditors;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{EditorChange, EditorState, load_editor_state, save_editor_state};

    #[test]
    fn the_line_is_due_for_the_first_editor_only_and_counts_as_shown_when_it_shows() {
        let mut editors = SnapEditors::default();
        let fresh = EditorState::default();
        assert!(!editors.introduction_due(&fresh, false), "a chip's Edit or the history says nothing and asks for no mark");
        assert!(editors.introduction_due(&fresh, true));
        editors.introduction_carried(1);
        assert!(!editors.introduction_due(&fresh, true), "a second editor made before the first shows says nothing");
        assert!(!editors.introduction_shown(2), "only the editor carrying it shows it");
        assert!(editors.introduction_shown(1));
        assert!(!editors.introduction_shown(1), "written once");
        assert!(!editors.introduction_due(&fresh, true), "silent after it was shown, though the write may not have landed");
    }

    #[test]
    fn a_mark_in_the_state_keeps_the_line_silent_and_an_editor_that_did_not_open_asks_for_no_mark() {
        let mut editors = SnapEditors::default();
        assert!(!editors.introduction_due(&EditorState { introduced: true, ..EditorState::default() }, true));
        // An editor that failed to open was never carried the line: it shows nothing.
        assert!(!editors.introduction_shown(1), "no mark is asked for");
        assert!(editors.introduction_due(&EditorState::default(), true), "the next editor says it");
    }

    #[test]
    fn the_mark_lands_once_in_the_state_file_and_a_close_keeps_it() {
        let scratch = ScratchDirectory::new("hexsnap_editor_introduced");
        let path = scratch.path.join("state.ini");
        assert!(!load_editor_state(Some(&path)).introduced, "no file: not introduced");
        let saved = save_editor_state(&path, EditorChange::Introduced).expect("saved");
        assert!(saved.introduced && load_editor_state(Some(&path)).introduced);
        save_editor_state(&path, EditorChange::Introduced).expect("saved again");
        let text = std::fs::read_to_string(&path).expect("read");
        assert_eq!(text.matches("introduced = true").count(), 1, "{text:?}");
        save_editor_state(&path, EditorChange::Remember(EditorState::default())).expect("a close");
        assert!(load_editor_state(Some(&path)).introduced, "a close keeps a line already shown");
    }
}
