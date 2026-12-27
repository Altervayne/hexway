//! What a running Hexway tells a setup or the uninstaller before they ask it
//! to quit: whether it holds the Windows taskbar's place, and what its quit
//! would end (a recording, edits in a Hexsnap editor not saved, an edited
//! recording being exported, a routine running, the 15 s taskbar trial, a
//! change waiting for Keep, the Bluetooth guard). Hexway puts the marks on its
//! host as they change; the installer reads them, so its first page says what
//! waits or goes, in one line, and nothing not saved is ever quit.

// -- Crate Imports --
use crate::ui::Busy;

/// What a Hexway is busy with, as bits on its host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct BusyMarks {
    pub(in crate::app) holds_taskbar: bool,
    pub(in crate::app) routine: bool,
    pub(in crate::app) trial: bool,
    pub(in crate::app) keep_or_revert: bool,
    pub(in crate::app) bluetooth: bool,
    pub(in crate::app) recording: bool,
    /// A Hexsnap editor holds edits not saved, or exports a recording.
    pub(in crate::app) unsaved_edit: bool,
    /// A Hexsnap editor exports a recording; `unsaved_edit` is set with it.
    pub(in crate::app) exporting: bool,
    /// Asked to quit, it stays with what `unsaved_edit` says and shows it: an
    /// older Hexway, which drops it, never says so.
    pub(in crate::app) asks_first: bool,
}

const HOLDS_TASKBAR: u32 = 1;
const ROUTINE: u32 = 2;
const TRIAL: u32 = 4;
const KEEP_OR_REVERT: u32 = 8;
const BLUETOOTH: u32 = 16;
const RECORDING: u32 = 32;
const UNSAVED_EDIT: u32 = 64;
const EXPORTING: u32 = 128;
const ASKS_FIRST: u32 = 256;

impl BusyMarks {
    /// The marks as the host carries them.
    pub(in crate::app) fn bits(self) -> u32 {
        [
            (self.holds_taskbar, HOLDS_TASKBAR),
            (self.routine, ROUTINE),
            (self.trial, TRIAL),
            (self.keep_or_revert, KEEP_OR_REVERT),
            (self.bluetooth, BLUETOOTH),
            (self.recording, RECORDING),
            (self.unsaved_edit, UNSAVED_EDIT),
            (self.exporting, EXPORTING),
            (self.asks_first, ASKS_FIRST),
        ]
        .into_iter()
        .filter(|(set, _)| *set)
        .fold(0, |bits, (_, bit)| bits | bit)
    }

    /// The marks a host carries as `bits`; bits it does not know are left.
    pub(in crate::app) fn from_bits(bits: u32) -> BusyMarks {
        BusyMarks {
            holds_taskbar: bits & HOLDS_TASKBAR != 0,
            routine: bits & ROUTINE != 0,
            trial: bits & TRIAL != 0,
            keep_or_revert: bits & KEEP_OR_REVERT != 0,
            bluetooth: bits & BLUETOOTH != 0,
            recording: bits & RECORDING != 0,
            unsaved_edit: bits & UNSAVED_EDIT != 0,
            exporting: bits & EXPORTING != 0,
            asks_first: bits & ASKS_FIRST != 0,
        }
    }

    /// The one line the page says: the first that applies. A recording
    /// comes first: its video is what the quit could lose; edits not saved
    /// come next.
    pub(in crate::app) fn busy(self) -> Option<Busy> {
        [
            (self.recording, Busy::Recording),
            (self.exporting, Busy::Exporting),
            (self.unsaved_edit, Busy::UnsavedEdit),
            (self.routine, Busy::Routine),
            (self.trial, Busy::Trial),
            (self.keep_or_revert, Busy::KeepOrRevert),
            (self.bluetooth, Busy::Bluetooth),
        ]
        .into_iter()
        .find_map(|(set, busy)| set.then_some(busy))
    }

    /// The marks of several Hexways together.
    pub(in crate::app) fn joined(self, other: BusyMarks) -> BusyMarks {
        BusyMarks::from_bits(self.bits() | other.bits())
    }

    /// The work a quit waits for: a recording, an export, or an edit.
    pub(in crate::app) fn waited_for(self) -> Option<Busy> {
        let waited = BusyMarks { recording: self.recording, exporting: self.exporting, unsaved_edit: self.unsaved_edit, ..BusyMarks::default() };
        waited.busy()
    }

    /// What a quit ends without waiting for it.
    pub(in crate::app) fn ended_by_a_quit(self) -> Option<Busy> {
        BusyMarks { recording: false, exporting: false, unsaved_edit: false, ..self }.busy()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::BusyMarks;
    use crate::ui::Busy;

    #[test]
    fn the_marks_survive_the_host_and_the_first_busy_line_wins() {
        let marks = BusyMarks { holds_taskbar: true, trial: true, bluetooth: true, ..BusyMarks::default() };
        assert_eq!(BusyMarks::from_bits(marks.bits()), marks);
        assert_eq!(marks.busy(), Some(Busy::Trial), "a trial is said before the Bluetooth guard");
        let routine = BusyMarks { routine: true, ..BusyMarks::default() };
        assert_eq!(marks.joined(routine).busy(), Some(Busy::Routine));
        assert_eq!(BusyMarks::default().bits(), 0, "an idle Hexway carries no mark");
        assert_eq!(BusyMarks::from_bits(0xFF00).busy(), None, "bits from a newer Hexway are left");
    }

    #[test]
    fn a_recording_sets_its_own_bit_is_said_first_and_its_end_clears_it() {
        let recording = BusyMarks { recording: true, routine: true, holds_taskbar: true, ..BusyMarks::default() };
        assert_eq!(recording.bits() & 32, 32);
        assert_eq!(BusyMarks::from_bits(recording.bits()), recording);
        assert_eq!(recording.busy(), Some(Busy::Recording), "the video comes before the routine");
        let ended = BusyMarks { recording: false, ..recording };
        assert_eq!(ended.bits() & 32, 0, "the bit goes with the recording");
        assert_eq!(ended.busy(), Some(Busy::Routine));
        let older = BusyMarks::from_bits(recording.bits() & !32);
        assert!(!older.recording, "a Hexway that never records never says so");
    }

    #[test]
    fn an_unsaved_edit_has_bit_64_and_its_line_comes_after_the_recording_and_before_the_rest() {
        let edit = BusyMarks { unsaved_edit: true, ..BusyMarks::default() };
        assert_eq!(edit.bits(), 64);
        assert_eq!(BusyMarks::from_bits(64), edit);
        let everything = BusyMarks::from_bits(127);
        assert_eq!(everything.busy(), Some(Busy::Recording), "the video still comes first");
        assert_eq!(BusyMarks { recording: false, ..everything }.busy(), Some(Busy::UnsavedEdit));
        let behind = BusyMarks { routine: true, trial: true, keep_or_revert: true, bluetooth: true, ..edit };
        assert_eq!(behind.busy(), Some(Busy::UnsavedEdit), "before the routine and the rest");
        assert_eq!(BusyMarks { unsaved_edit: false, ..behind }.busy(), Some(Busy::Routine), "saved: the next line");
        assert!(!BusyMarks::from_bits(63).unsaved_edit, "an older Hexway never says so");
    }

    #[test]
    fn an_export_sets_the_edit_s_bit_too_and_only_a_hexway_that_keeps_its_work_says_it_asks() {
        let export = BusyMarks { unsaved_edit: true, exporting: true, asks_first: true, ..BusyMarks::default() };
        assert_eq!((export.bits(), export.busy()), (64 + 128 + 256, Some(Busy::Exporting)));
        assert_eq!(BusyMarks::from_bits(export.bits()), export);
        assert!(!BusyMarks::from_bits(64).asks_first, "an older Hexway drops the edit it holds");
        assert_eq!(export.waited_for(), Some(Busy::Exporting));
        let routine = BusyMarks { routine: true, bluetooth: true, ..export };
        assert_eq!(routine.ended_by_a_quit(), Some(Busy::Routine), "the export hides nothing");
        assert_eq!(BusyMarks { routine: true, ..BusyMarks::default() }.waited_for(), None);
    }
}
