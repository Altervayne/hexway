//! Which file the next Undo or Redo walks. Each settings file keeps a history
//! of its own, and one step touches one file, so Undo takes the newest step
//! made in either: the order the steps were made in is kept here, newest
//! last, apart from the histories themselves. Each entry carries its step's
//! id, which the history keeps through every undo and redo, so an entry whose
//! step the history dropped past its bound, or took out of the middle, is the
//! one trimmed.

/// The two files the settings window edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum SettingsFile {
    Hexway,
    Hexpick,
}

/// The steps that can be undone and redone, by file and id, newest last.
#[derive(Clone, Debug, Default)]
pub(in crate::app::state) struct UndoOrder {
    undo: Vec<(SettingsFile, u64)>,
    redo: Vec<(SettingsFile, u64)>,
}

/// What a history can undo and redo now.
pub(in crate::app::state) type Counts = (usize, usize);

/// The ids of a history's undoable and redoable steps.
pub(in crate::app::state) type Ids<'a> = (&'a [u64], &'a [u64]);

impl UndoOrder {
    /// A new step of `file`, with the id its history gave it, was recorded:
    /// what that file could redo is gone.
    pub(in crate::app::state) fn recorded(&mut self, file: SettingsFile, id: u64) {
        self.undo.push((file, id));
        self.redo.retain(|(held, _)| *held != file);
    }

    /// The newest step of `file` was taken off again: a joined change that
    /// came back to where it began.
    pub(in crate::app::state) fn taken_off(&mut self, file: SettingsFile) {
        if let Some(index) = self.undo.iter().rposition(|(held, _)| *held == file) {
            self.undo.remove(index);
        }
    }

    /// A walk of `file`'s newest step was done: it moves to the other list.
    pub(in crate::app::state) fn walked(&mut self, file: SettingsFile, undo: bool) {
        let (from, to) = if undo { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(index) = from.iter().rposition(|(held, _)| *held == file) {
            to.push(from.remove(index));
        }
    }

    /// Drop every entry whose step its history no longer holds.
    pub(in crate::app::state) fn trim(&mut self, hexway: Ids<'_>, hexpick: Ids<'_>) {
        let ids = |file: SettingsFile| if file == SettingsFile::Hexway { hexway } else { hexpick };
        self.undo.retain(|(file, id)| ids(*file).0.contains(id));
        self.redo.retain(|(file, id)| ids(*file).1.contains(id));
    }

    /// What `next` answers once the entries of steps the histories no longer
    /// hold are trimmed, without changing the order: the file a walk will
    /// take, for a label read before the walk.
    pub(in crate::app::state) fn next_trimmed(
        &self,
        undo: bool,
        hexway: (Counts, Ids<'_>),
        hexpick: (Counts, Ids<'_>),
    ) -> Option<SettingsFile> {
        let mut trimmed = self.clone();
        trimmed.trim(hexway.1, hexpick.1);
        trimmed.next(undo, hexway.0, hexpick.0)
    }

    /// The file whose step an Undo (`undo`) or a Redo walks now: the newest
    /// made, or the other file when that one has nothing to walk.
    pub(in crate::app::state) fn next(&self, undo: bool, hexway: Counts, hexpick: Counts) -> Option<SettingsFile> {
        let list = if undo { &self.undo } else { &self.redo };
        let can = |file: SettingsFile| {
            let (undoable, redoable) = if file == SettingsFile::Hexway { hexway } else { hexpick };
            (if undo { undoable } else { redoable }) > 0
        };
        let newest = list.iter().rev().map(|(file, _)| *file).find(|file| can(*file));
        newest.or_else(|| [SettingsFile::Hexway, SettingsFile::Hexpick].into_iter().find(|file| can(*file)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SettingsFile::{Hexpick, Hexway}, UndoOrder};

    #[test]
    fn undo_takes_the_newest_step_of_either_file_and_redo_gives_it_back_in_order() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexpick, 1);
        order.recorded(Hexway, 2);
        assert_eq!(order.next(true, (2, 0), (1, 0)), Some(Hexway));
        order.walked(Hexway, true);
        assert_eq!(order.next(true, (1, 1), (1, 0)), Some(Hexpick), "one step touches one file");
        order.walked(Hexpick, true);
        assert_eq!(order.next(true, (1, 1), (0, 1)), Some(Hexway));
        assert_eq!(order.next(false, (1, 1), (0, 1)), Some(Hexpick), "the newest undone comes back first");
        order.walked(Hexpick, false);
        assert_eq!(order.next(false, (1, 1), (1, 0)), Some(Hexway));
    }

    #[test]
    fn a_new_step_clears_only_its_own_files_redo_and_a_file_with_nothing_yields() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexpick, 1);
        order.walked(Hexpick, true);
        order.walked(Hexway, true);
        order.recorded(Hexway, 2);
        assert_eq!(order.next(false, (1, 0), (0, 1)), Some(Hexpick), "its redo stays");
        assert_eq!(order.next(true, (0, 0), (1, 0)), Some(Hexpick), "an empty history yields");
        assert_eq!(order.next(true, (0, 0), (0, 0)), None);
        order.taken_off(Hexway);
        assert_eq!(order.next(true, (1, 0), (0, 0)), Some(Hexway), "the history decides what can be walked");
    }

    #[test]
    fn a_label_reads_the_step_the_walk_will_take_after_a_guarded_revert_left_a_stale_entry() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexpick, 1);
        order.recorded(Hexway, 2);
        // The guard took Hexway's step 2 back out of its history.
        let hexway = ((1, 0), (&[1_u64][..], &[][..]));
        let hexpick = ((1, 0), (&[1_u64][..], &[][..]));
        assert_eq!(order.next(true, hexway.0, hexpick.0), Some(Hexway), "untrimmed, the stale entry misleads");
        assert_eq!(order.next_trimmed(true, hexway, hexpick), Some(Hexpick), "the step Ctrl+Z will take");
        order.trim(hexway.1, hexpick.1);
        assert_eq!(order.next(true, hexway.0, hexpick.0), Some(Hexpick), "and the walk agrees");
    }

    #[test]
    fn the_entry_whose_step_the_history_dropped_goes_whether_it_was_oldest_or_in_the_middle() {
        let mut order = UndoOrder::default();
        for (file, id) in [(Hexway, 1), (Hexpick, 1), (Hexway, 2), (Hexway, 3)] {
            order.recorded(file, id);
        }
        order.trim((&[1, 2, 3], &[]), (&[], &[]));
        assert_eq!(order.undo, [(Hexway, 1), (Hexway, 2), (Hexway, 3)], "Hexpick's step is gone");
        // A guarded revert took step 2 out of the middle of Hexway's history.
        order.trim((&[1, 3], &[]), (&[], &[]));
        assert_eq!(order.undo, [(Hexway, 1), (Hexway, 3)], "that exact entry, not the oldest");
        order.walked(Hexway, true);
        order.trim((&[1], &[3]), (&[], &[]));
        assert_eq!(order.redo, [(Hexway, 3)]);
    }
}
