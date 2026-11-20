//! The status bar's line once an output came to something: copied, saved
//! under a name, or not, with the reason.

// -- Crate Imports --
use super::super::super::screen_tool::snap_save::SaveFailure;
use super::super::edit_worker::WriteFailure;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::platform::{CopyFailure, ReplaceRefused};

const COPIED: TextKey = TextKey::new("hexsnap.editor_output_copied");
const SAVED: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_saved", ["name"]);
const NOT_COPIED: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_not_copied", ["reason"]);
const NOT_SAVED: TemplateKey<1> = TemplateKey::new("hexsnap.editor_output_not_saved", ["reason"]);
const WHY_NO_SPACE: TextKey = TextKey::new("hexsnap.editor_output_why_no_space");
const WHY_IN_USE: TextKey = TextKey::new("hexsnap.editor_output_why_in_use");
const WHY_WRITE: TextKey = TextKey::new("hexsnap.editor_output_why_write");
const WHY_NAMES: TextKey = TextKey::new("hexsnap.editor_output_why_names");
const WHY_REFUSED: TextKey = TextKey::new("hexsnap.editor_output_why_refused");
const WHY_NOT_ENCODED: TextKey = TextKey::new("hexsnap.editor_output_why_not_encoded");
const WHY_NOT_DRAWN: TextKey = TextKey::new("hexsnap.editor_output_why_not_drawn");
const WHY_STOPPED: TextKey = TextKey::new("hexsnap.editor_output_why_stopped");
const WHY_CLIPBOARD_BUSY: TextKey = TextKey::new("hexsnap.editor_output_why_clipboard_busy");
const WHY_CLIPBOARD: TextKey = TextKey::new("hexsnap.editor_output_why_clipboard");
const WHY_DIALOG_OPEN: TextKey = TextKey::new("hexsnap.editor_output_why_dialog_open");
const WHY_DIALOG: TextKey = TextKey::new("hexsnap.editor_output_why_dialog");

/// Why an output came to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    NoSpace,
    InUse,
    Write,
    Names,
    Refused,
    NotEncoded,
    NotDrawn,
    /// The worker stopped, or its job broke.
    Stopped,
    ClipboardBusy,
    Clipboard,
    DialogOpen,
    Dialog,
}

impl Why {
    fn key(self) -> TextKey {
        match self {
            Why::NoSpace => WHY_NO_SPACE,
            Why::InUse => WHY_IN_USE,
            Why::Write => WHY_WRITE,
            Why::Names => WHY_NAMES,
            Why::Refused => WHY_REFUSED,
            Why::NotEncoded => WHY_NOT_ENCODED,
            Why::NotDrawn => WHY_NOT_DRAWN,
            Why::Stopped => WHY_STOPPED,
            Why::ClipboardBusy => WHY_CLIPBOARD_BUSY,
            Why::Clipboard => WHY_CLIPBOARD,
            Why::DialogOpen => WHY_DIALOG_OPEN,
            Why::Dialog => WHY_DIALOG,
        }
    }

    /// Why a write failed, other than the capture's file not being the one
    /// known, which asks with Save as instead.
    pub(super) fn of_write(failure: &WriteFailure) -> Why {
        match failure {
            WriteFailure::NotEncoded(_) | WriteFailure::Save(SaveFailure::NotEncoded) => Why::NotEncoded,
            WriteFailure::Save(SaveFailure::NoSpace) => Why::NoSpace,
            WriteFailure::Save(SaveFailure::Write(_) | SaveFailure::NoFolder) => Why::Write,
            WriteFailure::Save(SaveFailure::NamesTaken) => Why::Names,
            WriteFailure::Replace(ReplaceRefused::InUse) => Why::InUse,
            WriteFailure::Save(SaveFailure::Rename(_)) | WriteFailure::Replace(_) | WriteFailure::Refused(_) => Why::Refused,
        }
    }

    pub(super) fn of_copy(failure: CopyFailure) -> Why {
        match failure {
            CopyFailure::Busy => Why::ClipboardBusy,
            CopyFailure::Failed(_) => Why::Clipboard,
        }
    }
}

/// What an output came to, as the status bar says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Copied,
    /// Saved, under this file name.
    Saved(String),
    NotCopied(Why),
    NotSaved(Why),
}

impl Line {
    /// The words in `catalog`, and whether they say a failure.
    pub(super) fn words(&self, catalog: &Catalog) -> (String, bool) {
        match self {
            Line::Copied => (catalog.text(COPIED).to_owned(), false),
            Line::Saved(name) => (catalog.fill(SAVED, [name.as_str()]), false),
            Line::NotCopied(why) => (catalog.fill(NOT_COPIED, [catalog.text(why.key())]), true),
            Line::NotSaved(why) => (catalog.fill(NOT_SAVED, [catalog.text(why.key())]), true),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Line, Why};
    use crate::locale::Catalog;

    #[test]
    fn each_line_reads_in_english_and_french_and_says_whether_it_failed() {
        let english = Catalog::english();
        assert_eq!(Line::Copied.words(english), ("Copied".to_owned(), false));
        let name = "Screenshot 2026-11-18 110204 (edited).png".to_owned();
        assert_eq!(Line::Saved(name).words(english).0, "Saved as Screenshot 2026-11-18 110204 (edited).png");
        assert_eq!(Line::NotSaved(Why::NoSpace).words(english), ("Not saved: the drive is full".to_owned(), true));
        assert_eq!(Line::NotCopied(Why::ClipboardBusy).words(english).0, "Not copied: another program is using the clipboard");
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(Line::Copied.words(french).0, "Copi\u{e9}e");
        let (words, failed) = Line::NotSaved(Why::DialogOpen).words(french);
        assert!(failed && words.starts_with("Non enregistr\u{e9}e") && words.ends_with("une autre bo\u{ee}te de dialogue est ouverte"), "{words}");
        let every = [
            Why::NoSpace,
            Why::InUse,
            Why::Write,
            Why::Names,
            Why::Refused,
            Why::NotEncoded,
            Why::NotDrawn,
            Why::Stopped,
            Why::ClipboardBusy,
            Why::Clipboard,
            Why::DialogOpen,
            Why::Dialog,
        ];
        for catalog in [english, french] {
            for why in every {
                let (words, failed) = Line::NotSaved(why).words(catalog);
                assert!(failed && !words.contains('{') && !words.contains("hexsnap."), "{why:?}: {words}");
            }
        }
    }
}
