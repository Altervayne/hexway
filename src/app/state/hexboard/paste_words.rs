//! What the run chip says of a paste that ended, in the person's words.
//! Nothing of the item is in them. A paste that went as asked says nothing.

// -- Crate Imports --
use super::copy_writer::NotReady;
use super::paste::{NotWritten, PasteEnd, PasteReport};
use crate::hexboard::NotPasted;
use crate::platform::WriteFailure;
use crate::ui::copy::{
    BOARD_COPIED, BOARD_COPIED_ADMIN, BOARD_COPIED_WINDOW_GONE, BOARD_FILE_GONE, BOARD_NOT_COPIED, BOARD_OVERTAKEN, BOARD_PASTED_FILES,
    BOARD_SKIPPED_FILES, Phrase,
};

/// The line for `report`, and whether it says something failed.
pub(super) fn paste_line(report: &PasteReport) -> Option<(Phrase, bool)> {
    let line = match &report.end {
        PasteEnd::Pasted if report.skipped > 0 => {
            let skipped = Phrase::counted(BOARD_SKIPPED_FILES, report.skipped);
            return Some((Phrase::counted(BOARD_PASTED_FILES, report.files).with_phrase("gone", skipped), false));
        }
        PasteEnd::Pasted => return None,
        PasteEnd::Copied(NotPasted::ClipboardChanged) | PasteEnd::NotWritten(NotWritten::Failed(WriteFailure::Overtaken)) => BOARD_OVERTAKEN,
        PasteEnd::Copied(NotPasted::Elevated) => return Some((Phrase::new(BOARD_COPIED_ADMIN), false)),
        PasteEnd::Copied(NotPasted::TargetGone) => return Some((Phrase::new(BOARD_COPIED_WINDOW_GONE), false)),
        PasteEnd::Copied(
            NotPasted::NoTarget
            | NotPasted::AnotherWindow
            | NotPasted::WinKeyHeld
            | NotPasted::TooLate
            | NotPasted::NotResponding
            | NotPasted::KeysRefused,
        ) => return Some((Phrase::new(BOARD_COPIED), false)),
        PasteEnd::NotWritten(NotWritten::NotReady(NotReady::FilesGone)) => BOARD_FILE_GONE,
        PasteEnd::NotWritten(_) => BOARD_NOT_COPIED,
    };
    Some((Phrase::new(line), true))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::paste_line;
    use crate::app::state::hexboard::copy_writer::NotReady;
    use crate::app::state::hexboard::paste::{NotWritten, PasteEnd, PasteReport};
    use crate::hexboard::NotPasted;
    use crate::locale::Catalog;
    use crate::platform::WriteFailure;

    fn said(end: PasteEnd, skipped: usize, files: usize) -> Option<(String, bool)> {
        paste_line(&PasteReport { end, skipped, files }).map(|(line, failed)| (line.render(Catalog::english()), failed))
    }

    #[test]
    fn a_paste_that_went_as_asked_is_quiet_and_every_other_end_has_its_line() {
        assert_eq!(said(PasteEnd::Pasted, 0, 3), None);
        assert_eq!(said(PasteEnd::Pasted, 1, 3), Some(("Pasted 3 files. 1 is gone and was skipped.".to_owned(), false)));
        let copied = |reason| said(PasteEnd::Copied(reason), 0, 0).expect("said");
        for reason in [
            NotPasted::NoTarget,
            NotPasted::AnotherWindow,
            NotPasted::WinKeyHeld,
            NotPasted::TooLate,
            NotPasted::NotResponding,
            NotPasted::KeysRefused,
        ] {
            assert_eq!(copied(reason), ("Copied. Press Ctrl+V.".to_owned(), false));
        }
        assert!(copied(NotPasted::Elevated).0.contains("administrator"));
        assert_eq!(copied(NotPasted::TargetGone).0, "Copied. The window is gone.");
    }

    #[test]
    fn a_copy_made_meanwhile_has_its_own_words_and_never_claims_the_item_is_there() {
        let overtaken = Some(("Not pasted: something else was copied meanwhile.".to_owned(), true));
        assert_eq!(said(PasteEnd::Copied(NotPasted::ClipboardChanged), 0, 0), overtaken);
        assert_eq!(said(PasteEnd::NotWritten(NotWritten::Failed(WriteFailure::Overtaken)), 0, 0), overtaken);
        assert_eq!(said(PasteEnd::NotWritten(NotWritten::NotReady(NotReady::FilesGone)), 0, 0).expect("said").0, "That file is gone.");
        for reason in [NotWritten::NoStore, NotWritten::Unanswered, NotWritten::Failed(WriteFailure::Busy), NotWritten::NotReady(NotReady::Late)] {
            assert_eq!(said(PasteEnd::NotWritten(reason), 0, 0).expect("said").0, "Hexboard could not copy that item.");
        }
    }
}
