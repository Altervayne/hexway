//! What Hexsnap's chip says about a capture: whether it was copied and
//! saved, copied only, not saved (it stays on the clipboard and in memory,
//! with a folder to choose), or not copied (the clipboard was busy or
//! refused it), with the file's name or why under it. An app hiding its
//! window from captures, or a fullscreen app taken whole, is said under the
//! first line in place of the file's name. Text read in Text mode has its
//! own lines: how many were copied, none found, no recognition language
//! (with Windows' settings to add one), not read, or not copied (offered to
//! copy again). Pure: the words are the catalog's, the facts are given.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::snap_chip_edit::EditOffer;
use super::snap_save::SaveFailure;
use crate::locale::Catalog;
use crate::platform::CopyFailure;
use crate::screen_tools::RecognizedText;
use crate::ui::copy::{
    SNAP_CHOOSE_FOLDER, SNAP_CLIPBOARD_BUSY, SNAP_CLIPBOARD_CHANGED, SNAP_CLIPBOARD_REFUSED, SNAP_COPIED,
    SNAP_COPIED_SAVED, SNAP_COPY_TEXT, SNAP_EDIT, SNAP_FULLSCREEN, SNAP_LANGUAGE_SETTINGS, SNAP_NOT_COPIED, SNAP_NOT_COPIED_EITHER,
    SNAP_NOT_SAVED, SNAP_NO_TEXT, SNAP_NO_TEXT_LANGUAGE, SNAP_ON_CLIPBOARD, SNAP_OPEN, SNAP_PRIVACY, SNAP_SAVED_TO,
    SNAP_SAVE_OFF, SNAP_SHOW_IN_FOLDER, SNAP_TEXT_COPIED, SNAP_TEXT_NOT_COPIED, SNAP_TEXT_NOT_READ, SNAP_TEXT_REFUSED,
    SNAP_TOO_LARGE, SNAP_TOO_MANY,
};
use crate::ui::copy::HISTORY;
use crate::ui::{ChipAction, ChipFace, NoteMark};

/// What became of a capture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CaptureOutcome {
    pub(super) copied: Result<(), CopyFailure>,
    /// How saving went; `None` when saving is off.
    pub(super) saved: Option<Result<PathBuf, SaveFailure>>,
    /// The app whose window shows black in the capture, by its name.
    pub(super) hidden_app: Option<String>,
    /// The whole screen was taken under a fullscreen app.
    pub(super) fullscreen: bool,
    /// The thumbnail's size in pixels, once made.
    pub(super) thumbnail: Option<(u32, u32)>,
    /// Whether it can be edited, and the limit that says no.
    pub(super) edit: EditOffer,
    /// Its size in pixels, which Edit is checked against when it is asked.
    pub(super) pixels: (u32, u32),
    /// Its history entry is known, so Edit can read the image it keeps.
    pub(super) entry: bool,
}

/// The chip for `outcome`, in `catalog`'s words.
pub(super) fn capture_face(outcome: &CaptureOutcome, catalog: &Catalog) -> ChipFace {
    let text = |key| catalog.text(key).to_owned();
    let note = match (&outcome.hidden_app, outcome.fullscreen) {
        (Some(app), _) => Some(catalog.fill(SNAP_PRIVACY, [app])),
        (None, true) => Some(text(SNAP_FULLSCREEN)),
        (None, false) => None,
    };
    let editable = outcome.edit == EditOffer::Offered;
    let opened = |path: &Path| -> Vec<(ChipAction, String)> {
        match path.file_name() {
            Some(_) => editable
                .then(|| (ChipAction::Edit, text(SNAP_EDIT)))
                .into_iter()
                .chain([(ChipAction::Open, text(SNAP_OPEN)), (ChipAction::ShowInFolder, text(SNAP_SHOW_IN_FOLDER))])
                .collect(),
            None => Vec::new(),
        }
    };
    // A capture with no file is edited from the image its history entry keeps.
    let unsaved: Vec<(ChipAction, String)> = (editable && outcome.entry).then(|| (ChipAction::Edit, text(SNAP_EDIT))).into_iter().collect();
    // An image that could not be encoded has nothing to save elsewhere.
    let encoded = !matches!(outcome.saved, Some(Err(SaveFailure::NotEncoded)));
    let choose: Vec<(ChipAction, String)> = encoded.then(|| (ChipAction::ChooseFolder, text(SNAP_CHOOSE_FOLDER))).into_iter().collect();
    let reason = |failure: &CopyFailure| match failure {
        CopyFailure::Busy => text(SNAP_CLIPBOARD_BUSY),
        CopyFailure::Failed(_) => text(SNAP_CLIPBOARD_REFUSED),
    };
    let (title, detail, actions) = match (&outcome.copied, &outcome.saved) {
        (Ok(()), Some(Ok(path))) => (SNAP_COPIED_SAVED, note.unwrap_or_else(|| file_name(path)), opened(path)),
        (Ok(()), None) => (SNAP_COPIED, note.unwrap_or_else(|| text(SNAP_SAVE_OFF)), unsaved),
        (Ok(()), Some(Err(_))) => (SNAP_NOT_SAVED, text(SNAP_ON_CLIPBOARD), choose),
        (Err(failure), Some(Ok(path))) => {
            let folder = path.parent().map(file_name).unwrap_or_default();
            let detail = format!("{} {}", reason(failure), catalog.fill(SNAP_SAVED_TO, [&folder]));
            (SNAP_NOT_COPIED, detail, opened(path))
        }
        (Err(failure), None) => (SNAP_NOT_COPIED, format!("{} {}", reason(failure), text(SNAP_SAVE_OFF)), unsaved),
        (Err(_), Some(Err(_))) => (SNAP_NOT_SAVED, text(SNAP_NOT_COPIED_EITHER), choose),
    };
    // Every capture is in the history, saved or not, so the link ends each card.
    let actions = actions.into_iter().chain([(ChipAction::History, text(HISTORY))]).collect();
    // A limit that kept the editor shut leads the first line, as a sentence of its own.
    let title = match outcome.edit {
        EditOffer::Offered => text(title),
        EditOffer::TooLarge => format!("{} {}", text(SNAP_TOO_LARGE), text(title)),
        EditOffer::TooMany => format!("{} {}", text(SNAP_TOO_MANY), text(title)),
    };
    ChipFace::Card { thumbnail: outcome.thumbnail, title, detail, actions }
}

/// What became of the text read from a capture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TextOutcome {
    Copied(RecognizedText),
    /// Read and not copied, as the clipboard said why; the chip offers it.
    NotCopied(CopyFailure),
    /// Read and not copied, as something else was copied since the take;
    /// the chip offers it.
    ClipboardChanged(RecognizedText),
    /// Nothing read; the clipboard keeps what it held.
    NothingFound,
    /// No recognizer for the person's languages.
    NoLanguage,
    /// The recognizer failed or did not answer in time.
    NotRead,
}

impl TextOutcome {
    /// What came of the text, as an error-stream line: no word of it.
    pub(super) fn said(&self) -> &'static str {
        match self {
            TextOutcome::Copied(_) => "hexway: the capture's text was copied",
            TextOutcome::NotCopied(_) => "hexway: the capture's text was not copied",
            TextOutcome::ClipboardChanged(_) => "hexway: the capture's text was not copied, as the clipboard changed",
            TextOutcome::NothingFound => "hexway: no text was found in the capture",
            TextOutcome::NoLanguage => "hexway: no text recognition language is installed",
            TextOutcome::NotRead => "hexway: the capture's text could not be read",
        }
    }
}

/// The chip for text read from a capture, in `catalog`'s words. One line
/// copied is a note; more show the start of the first under the count. Text
/// not copied is offered to copy.
pub(super) fn text_face(outcome: &TextOutcome, catalog: &Catalog) -> ChipFace {
    let text = |key| catalog.text(key).to_owned();
    let note = |mark, words| ChipFace::Line { mark, text: words, action: None };
    let history = || (ChipAction::History, text(HISTORY));
    let not_copied = |reason| ChipFace::Card {
        thumbnail: None,
        title: text(SNAP_TEXT_NOT_COPIED),
        detail: text(reason),
        actions: vec![(ChipAction::CopyText, text(SNAP_COPY_TEXT)), history()],
    };
    match outcome {
        // Text that was read is in the history, so its chip links there.
        TextOutcome::Copied(read) if read.lines == 1 => ChipFace::Line {
            mark: NoteMark::Letters,
            text: catalog.count(SNAP_TEXT_COPIED, 1, []),
            action: Some(history()),
        },
        TextOutcome::Copied(read) => {
            let title = catalog.count(SNAP_TEXT_COPIED, read.lines, []);
            ChipFace::Card { thumbnail: None, title, detail: read.preview.clone(), actions: vec![history()] }
        }
        TextOutcome::NotCopied(CopyFailure::Busy) => not_copied(SNAP_CLIPBOARD_BUSY),
        TextOutcome::NotCopied(CopyFailure::Failed(_)) => not_copied(SNAP_TEXT_REFUSED),
        TextOutcome::ClipboardChanged(_) => not_copied(SNAP_CLIPBOARD_CHANGED),
        TextOutcome::NothingFound => note(NoteMark::Letters, text(SNAP_NO_TEXT)),
        TextOutcome::NoLanguage => ChipFace::Line {
            mark: NoteMark::Info,
            text: text(SNAP_NO_TEXT_LANGUAGE),
            action: Some((ChipAction::LanguageSettings, text(SNAP_LANGUAGE_SETTINGS))),
        },
        TextOutcome::NotRead => note(NoteMark::None, text(SNAP_TEXT_NOT_READ)),
    }
}

/// A path's last name, as Explorer shows it.
fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptureOutcome, EditOffer, TextOutcome, capture_face, text_face};
    use crate::app::state::screen_tool::snap_save::SaveFailure;
    use crate::locale::Catalog;
    use crate::platform::CopyFailure;
    use crate::screen_tools::RecognizedText;
    use crate::ui::{ChipAction, ChipFace, NoteMark};
    use std::path::PathBuf;

    fn saved() -> Option<Result<PathBuf, SaveFailure>> {
        Some(Ok(PathBuf::from(r"C:\Users\Someone\Pictures\Screenshots\Screenshot 2026-11-04 145203.png")))
    }

    fn outcome(copied: Result<(), CopyFailure>, saved: Option<Result<PathBuf, SaveFailure>>) -> CaptureOutcome {
        CaptureOutcome { copied, saved, hidden_app: None, fullscreen: false, thumbnail: Some((80, 45)), edit: EditOffer::Offered, pixels: (80, 45), entry: true }
    }

    fn lines(face: ChipFace) -> (String, String, Vec<ChipAction>) {
        let ChipFace::Card { title, detail, actions, .. } = face else { panic!("a capture's chip is a card") };
        (title, detail, actions.into_iter().map(|(action, _)| action).collect())
    }

    #[test]
    fn each_outcome_has_its_own_lines_and_actions() {
        let english = Catalog::english();
        let (title, detail, actions) = lines(capture_face(&outcome(Ok(()), saved()), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Copied and saved", "Screenshot 2026-11-04 145203.png"));
        assert_eq!(actions, [ChipAction::Edit, ChipAction::Open, ChipAction::ShowInFolder, ChipAction::History], "Edit leads");
        let (title, detail, actions) = lines(capture_face(&outcome(Ok(()), None), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Copied", "Save captures is off."));
        assert_eq!(actions, [ChipAction::Edit, ChipAction::History], "saving off: Edit reads the image the history kept");
        let unnoted = CaptureOutcome { entry: false, ..outcome(Ok(()), None) };
        assert_eq!(lines(capture_face(&unnoted, english)).2, [ChipAction::History], "no entry, no image to edit");
        let limited = CaptureOutcome { edit: EditOffer::TooLarge, ..outcome(Ok(()), None) };
        assert_eq!(lines(capture_face(&limited, english)).2, [ChipAction::History], "past the limit: no Edit");
        let refused = Some(Err(SaveFailure::NoSpace));
        let (title, detail, actions) = lines(capture_face(&outcome(Ok(()), refused.clone()), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Not saved", "It is on the clipboard."));
        assert_eq!(actions, [ChipAction::ChooseFolder, ChipAction::History], "never a silent loss");
        let (title, detail, _) = lines(capture_face(&outcome(Err(CopyFailure::Busy), saved()), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Not copied", "The clipboard is busy. Saved to Screenshots."));
        let (title, _, actions) = lines(capture_face(&outcome(Err(CopyFailure::Failed(5)), refused), english));
        assert_eq!((title.as_str(), actions), ("Not saved", vec![ChipAction::ChooseFolder, ChipAction::History]));
        let unencoded = Some(Err(SaveFailure::NotEncoded));
        let (_, _, actions) = lines(capture_face(&outcome(Err(CopyFailure::Failed(0)), unencoded), english));
        assert_eq!(actions, [ChipAction::History], "nothing to save elsewhere, the entry is still in the history");
    }

    #[test]
    fn a_limit_leads_the_first_line_and_drops_edit_while_the_rest_of_the_chip_stays() {
        let english = Catalog::english();
        for (edit, said) in [
            (EditOffer::TooLarge, "Too large to edit. Copied and saved"),
            (EditOffer::TooMany, "Too many editors open. Copied and saved"),
        ] {
            let limited = CaptureOutcome { edit, ..outcome(Ok(()), saved()) };
            let (title, detail, actions) = lines(capture_face(&limited, english));
            assert_eq!((title.as_str(), detail.as_str()), (said, "Screenshot 2026-11-04 145203.png"), "{edit:?}");
            assert_eq!(actions, [ChipAction::Open, ChipAction::ShowInFolder, ChipAction::History], "{edit:?}");
        }
    }

    #[test]
    fn an_app_hidden_from_the_capture_is_named_and_a_fullscreen_take_is_said() {
        let english = Catalog::english();
        let mut hidden = outcome(Ok(()), saved());
        hidden.hidden_app = Some("1Password".to_owned());
        let (_, detail, _) = lines(capture_face(&hidden, english));
        assert_eq!(detail, "1Password hides its window from captures, so it shows black.");
        let mut whole = outcome(Ok(()), None);
        whole.fullscreen = true;
        let (_, detail, _) = lines(capture_face(&whole, english));
        assert_eq!(detail, "Whole screen captured. A fullscreen app is in front.");
        let french = Catalog::bundled("fr").expect("bundled");
        let (title, _, _) = lines(capture_face(&outcome(Ok(()), saved()), french));
        assert_eq!(title, "Copi\u{e9}e et enregistr\u{e9}e");
    }

    #[test]
    fn text_read_says_how_many_lines_were_copied_and_each_failure_says_so() {
        let english = Catalog::english();
        let read = |count| TextOutcome::Copied(RecognizedText { text: String::new(), lines: count, preview: "Every surface...".to_owned() });
        let line = |mark, text: &str| ChipFace::Line { mark, text: text.to_owned(), action: None };
        let linked = |text: &str| ChipFace::Line {
            mark: NoteMark::Letters,
            text: text.to_owned(),
            action: Some((ChipAction::History, "History".to_owned())),
        };
        assert_eq!(text_face(&read(1), english), linked("Copied 1 line of text"));
        let (title, detail, actions) = lines(text_face(&read(3), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Copied 3 lines of text", "Every surface..."));
        assert_eq!(actions, [ChipAction::History]);
        assert_eq!(text_face(&TextOutcome::NothingFound, english), line(NoteMark::Letters, "No text found."));
        let ChipFace::Line { mark, text, action } = text_face(&TextOutcome::NoLanguage, english) else { panic!("a line") };
        assert_eq!((mark, text.as_str()), (NoteMark::Info, "No text recognition language is installed."));
        assert_eq!(action, Some((ChipAction::LanguageSettings, "Open Windows Settings".to_owned())), "it names the fix");
        assert_eq!(text_face(&TextOutcome::NotRead, english), line(NoteMark::None, "The text could not be read."));
        let (title, detail, actions) = lines(text_face(&TextOutcome::NotCopied(CopyFailure::Busy), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Text not copied", "The clipboard is busy."));
        assert_eq!(actions, [ChipAction::CopyText, ChipAction::History], "never a silent loss: the text is offered");
        let changed = TextOutcome::ClipboardChanged(RecognizedText { text: "x".to_owned(), lines: 1, preview: "x".to_owned() });
        let (title, detail, actions) = lines(text_face(&changed, english));
        assert_eq!((title.as_str(), detail.as_str()), ("Text not copied", "Something else was copied while the text was read."));
        assert_eq!(actions, [ChipAction::CopyText, ChipAction::History]);
        assert_eq!(lines(text_face(&TextOutcome::NotCopied(CopyFailure::Failed(5)), english)).1, "The clipboard refused the text.");
        assert!(!TextOutcome::NothingFound.said().contains("above"), "the error stream says what happened");
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(lines(text_face(&changed, french)).0, "Texte non copi\u{e9}");
        let ChipFace::Line { text, action, .. } = text_face(&read(1), french) else { panic!("a line") };
        assert_eq!(text, "1\u{a0}ligne de texte copi\u{e9}e");
        assert_eq!(action, Some((ChipAction::History, "Historique".to_owned())), "the tip is the link's name");
        assert_eq!(lines(text_face(&read(3), french)).0, "3\u{a0}lignes de texte copi\u{e9}es");
    }

    #[test]
    fn a_card_with_the_history_icon_fits_the_widest_card_in_every_language() {
        use crate::locale::offered_languages;
        use crate::render::RenderDevice;
        use crate::ui::card_fits;
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let short = Some(Ok(PathBuf::from(r"C:\a\b.png")));
        let refused = Some(Err(SaveFailure::NoSpace));
        let read = RecognizedText { text: String::new(), lines: 3, preview: "x".to_owned() };
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            let faces = [
                capture_face(&outcome(Ok(()), short.clone()), catalog),
                capture_face(&CaptureOutcome { edit: EditOffer::TooLarge, ..outcome(Ok(()), short.clone()) }, catalog),
                capture_face(&CaptureOutcome { edit: EditOffer::TooMany, ..outcome(Ok(()), short.clone()) }, catalog),
                capture_face(&outcome(Ok(()), refused.clone()), catalog),
                text_face(&TextOutcome::NotCopied(CopyFailure::Busy), catalog),
                text_face(&TextOutcome::Copied(read.clone()), catalog),
            ];
            for face in faces {
                assert!(card_fits(&measure, &face), "{tag}: {face:?} is wider than the card's 480");
            }
            // The one-line text chip, which `card_fits` leaves alone, with the icon.
            let one_line = RecognizedText { text: String::new(), lines: 1, preview: String::new() };
            let line = text_face(&TextOutcome::Copied(one_line), catalog);
            assert!(matches!(line, ChipFace::Line { action: Some((ChipAction::History, _)), .. }));
            let width = crate::ui::chip_size(&measure, &line, 10_000.0).width;
            assert!(width <= 480.0 + 16.0, "{tag}: the one-line text chip is {width} wide, past the cap and its margin");
        }
    }
}
