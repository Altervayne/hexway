//! Which file the next Undo or Redo walks. Each settings file keeps a history
//! of its own, and one step touches one file, so Undo takes the newest step
//! made in any of them: the order the steps were made in is kept here,
//! newest last, apart from the histories themselves. Each entry carries its
//! step's id, which the history keeps through every undo and redo, so an
//! entry whose step the history dropped past its bound, or took out of the
//! middle, is the one trimmed. The files are a list, so a side module's file
//! joins it as one more.

/// The files the settings window edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum SettingsFile {
    Hexway,
    Hexpick,
    Hexspan,
    Hexsnap,
    Hexboard,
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

/// One file's history as the order reads it: what it can walk, and the ids
/// it still holds.
pub(in crate::app::state) type Held<'a> = (SettingsFile, Counts, Ids<'a>);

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
    pub(in crate::app::state) fn trim(&mut self, files: &[Held<'_>]) {
        let ids = |file: SettingsFile| files.iter().find(|(held, _, _)| *held == file).map(|(_, _, ids)| *ids);
        self.undo.retain(|(file, id)| ids(*file).is_some_and(|ids| ids.0.contains(id)));
        self.redo.retain(|(file, id)| ids(*file).is_some_and(|ids| ids.1.contains(id)));
    }

    /// What `next` answers once the entries of steps the histories no longer
    /// hold are trimmed, without changing the order: the file a walk will
    /// take, for a label read before the walk.
    pub(in crate::app::state) fn next_trimmed(&self, undo: bool, files: &[Held<'_>]) -> Option<SettingsFile> {
        let mut trimmed = self.clone();
        trimmed.trim(files);
        trimmed.next(undo, files)
    }

    /// The file whose step an Undo (`undo`) or a Redo walks now: the newest
    /// made, or the first file in `files` that has something to walk.
    pub(in crate::app::state) fn next(&self, undo: bool, files: &[Held<'_>]) -> Option<SettingsFile> {
        let list = if undo { &self.undo } else { &self.redo };
        let can = |file: SettingsFile| {
            files.iter().find(|(held, _, _)| *held == file).is_some_and(|(_, (undoable, redoable), _)| {
                (if undo { *undoable } else { *redoable }) > 0
            })
        };
        let newest = list.iter().rev().map(|(file, _)| *file).find(|file| can(*file));
        newest.or_else(|| files.iter().map(|(file, _, _)| *file).find(|file| can(*file)))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Held, SettingsFile::{Hexpick, Hexsnap, Hexspan, Hexway}, UndoOrder};

    const NONE: (&[u64], &[u64]) = (&[], &[]);

    /// Four files' counts, each holding every id the order asks of it; Hexsnap's
    /// has nothing to walk.
    fn counts(hexway: (usize, usize), hexpick: (usize, usize), hexspan: (usize, usize)) -> [Held<'static>; 4] {
        const ALL: (&[u64], &[u64]) = (&[1, 2, 3], &[1, 2, 3]);
        [(Hexway, hexway, ALL), (Hexpick, hexpick, ALL), (Hexspan, hexspan, ALL), (Hexsnap, (0, 0), NONE)]
    }

    /// Four files' counts, Hexsnap's among them.
    fn counts_of_four(counts: [(usize, usize); 4]) -> [Held<'static>; 4] {
        const ALL: (&[u64], &[u64]) = (&[1, 2, 3], &[1, 2, 3]);
        [(Hexway, counts[0], ALL), (Hexpick, counts[1], ALL), (Hexspan, counts[2], ALL), (Hexsnap, counts[3], ALL)]
    }

    #[test]
    fn undo_takes_the_newest_step_of_any_file_and_redo_gives_it_back_in_order() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexpick, 1);
        order.recorded(Hexspan, 1);
        order.recorded(Hexway, 2);
        assert_eq!(order.next(true, &counts((2, 0), (1, 0), (1, 0))), Some(Hexway));
        order.walked(Hexway, true);
        assert_eq!(order.next(true, &counts((1, 1), (1, 0), (1, 0))), Some(Hexspan), "one step touches one file");
        order.walked(Hexspan, true);
        assert_eq!(order.next(true, &counts((1, 1), (1, 0), (0, 1))), Some(Hexpick));
        order.walked(Hexpick, true);
        assert_eq!(order.next(true, &counts((1, 1), (0, 1), (0, 1))), Some(Hexway));
        assert_eq!(order.next(false, &counts((1, 1), (0, 1), (0, 1))), Some(Hexpick), "the newest undone first");
        order.walked(Hexpick, false);
        assert_eq!(order.next(false, &counts((1, 1), (1, 0), (0, 1))), Some(Hexspan));
        order.walked(Hexspan, false);
        assert_eq!(order.next(false, &counts((1, 1), (1, 0), (1, 0))), Some(Hexway));
    }

    #[test]
    fn undo_walks_all_four_files_in_the_order_the_steps_were_made_and_redo_gives_them_back() {
        let mut order = UndoOrder::default();
        for (file, id) in [(Hexsnap, 1), (Hexway, 1), (Hexspan, 1), (Hexpick, 1), (Hexsnap, 2)] {
            order.recorded(file, id);
        }
        let mut walked = Vec::new();
        let mut counts = [(1, 0), (1, 0), (1, 0), (2, 0)];
        while let Some(file) = order.next(true, &counts_of_four(counts)) {
            let index = [Hexway, Hexpick, Hexspan, Hexsnap].iter().position(|held| *held == file).unwrap();
            counts[index] = (counts[index].0 - 1, counts[index].1 + 1);
            order.walked(file, true);
            walked.push(file);
        }
        assert_eq!(walked, [Hexsnap, Hexpick, Hexspan, Hexway, Hexsnap], "newest first, Hexsnap's two apart");
        let mut again = Vec::new();
        while let Some(file) = order.next(false, &counts_of_four(counts)) {
            let index = [Hexway, Hexpick, Hexspan, Hexsnap].iter().position(|held| *held == file).unwrap();
            counts[index] = (counts[index].0 + 1, counts[index].1 - 1);
            order.walked(file, false);
            again.push(file);
        }
        assert_eq!(again, [Hexsnap, Hexway, Hexspan, Hexpick, Hexsnap], "redo in the order they were undone");
    }

    #[test]
    fn a_new_step_clears_only_its_own_files_redo_and_a_file_with_nothing_yields() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexspan, 1);
        order.walked(Hexspan, true);
        order.walked(Hexway, true);
        order.recorded(Hexway, 2);
        assert_eq!(order.next(false, &counts((1, 0), (0, 0), (0, 1))), Some(Hexspan), "its redo stays");
        assert_eq!(order.next(true, &counts((0, 0), (0, 0), (1, 0))), Some(Hexspan), "an empty history yields");
        assert_eq!(order.next(true, &counts((0, 0), (0, 0), (0, 0))), None);
        order.taken_off(Hexway);
        assert_eq!(order.next(true, &counts((1, 0), (0, 0), (0, 0))), Some(Hexway), "the history decides");
    }

    #[test]
    fn a_label_reads_the_step_the_walk_will_take_after_a_guarded_revert_left_a_stale_entry() {
        let mut order = UndoOrder::default();
        order.recorded(Hexway, 1);
        order.recorded(Hexpick, 1);
        order.recorded(Hexway, 2);
        // The guard took Hexway's step 2 back out of its history.
        let files = [
            (Hexway, (1, 0), (&[1_u64][..], &[][..])),
            (Hexpick, (1, 0), (&[1_u64][..], &[][..])),
            (Hexspan, (0, 0), NONE),
            (Hexsnap, (0, 0), NONE),
        ];
        assert_eq!(order.next(true, &files), Some(Hexway), "untrimmed, the stale entry misleads");
        assert_eq!(order.next_trimmed(true, &files), Some(Hexpick), "the step Ctrl+Z will take");
        order.trim(&files);
        assert_eq!(order.next(true, &files), Some(Hexpick), "and the walk agrees");
    }

    #[test]
    fn the_entry_whose_step_the_history_dropped_goes_whether_it_was_oldest_or_in_the_middle() {
        let mut order = UndoOrder::default();
        for (file, id) in [(Hexway, 1), (Hexpick, 1), (Hexway, 2), (Hexway, 3), (Hexspan, 1)] {
            order.recorded(file, id);
        }
        let held = |hexway: (&'static [u64], &'static [u64])| {
            [(Hexway, (0, 0), hexway), (Hexpick, (0, 0), NONE), (Hexspan, (0, 0), NONE), (Hexsnap, (0, 0), NONE)]
        };
        order.trim(&held((&[1, 2, 3], &[])));
        assert_eq!(order.undo, [(Hexway, 1), (Hexway, 2), (Hexway, 3)], "the side files' steps are gone");
        // A guarded revert took step 2 out of the middle of Hexway's history.
        order.trim(&held((&[1, 3], &[])));
        assert_eq!(order.undo, [(Hexway, 1), (Hexway, 3)], "that exact entry, not the oldest");
        order.walked(Hexway, true);
        order.trim(&held((&[1], &[3])));
        assert_eq!(order.redo, [(Hexway, 3)]);
    }
}
