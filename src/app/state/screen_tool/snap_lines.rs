//! What Hexsnap's chip says about a capture: whether it was copied and
//! saved, copied only, not saved (it stays on the clipboard and in memory,
//! with a folder to choose), or not copied (the clipboard was busy or
//! refused it), with the file's name or why under it. An app hiding its
//! window from captures, or a fullscreen app taken whole, is said under the
//! first line in place of the file's name. Pure: the words are the
//! catalog's, the facts are given.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::snap_save::SaveFailure;
use crate::locale::Catalog;
use crate::platform::CopyFailure;
use crate::ui::copy::{
    SNAP_CHOOSE_FOLDER, SNAP_CLIPBOARD_BUSY, SNAP_CLIPBOARD_REFUSED, SNAP_COPIED, SNAP_COPIED_SAVED, SNAP_FULLSCREEN,
    SNAP_NOT_COPIED, SNAP_NOT_COPIED_EITHER, SNAP_NOT_SAVED, SNAP_ON_CLIPBOARD, SNAP_OPEN, SNAP_PRIVACY, SNAP_SAVED_TO,
    SNAP_SAVE_OFF, SNAP_SHOW_IN_FOLDER,
};
use crate::ui::{ChipAction, ChipFace};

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
}

/// The chip for `outcome`, in `catalog`'s words.
pub(super) fn capture_face(outcome: &CaptureOutcome, catalog: &Catalog) -> ChipFace {
    let text = |key| catalog.text(key).to_owned();
    let note = match (&outcome.hidden_app, outcome.fullscreen) {
        (Some(app), _) => Some(catalog.fill(SNAP_PRIVACY, [app])),
        (None, true) => Some(text(SNAP_FULLSCREEN)),
        (None, false) => None,
    };
    let opened = |path: &Path| match path.file_name() {
        Some(_) => vec![(ChipAction::Open, text(SNAP_OPEN)), (ChipAction::ShowInFolder, text(SNAP_SHOW_IN_FOLDER))],
        None => Vec::new(),
    };
    // An image that could not be encoded has nothing to save elsewhere.
    let encoded = !matches!(outcome.saved, Some(Err(SaveFailure::NotEncoded)));
    let choose: Vec<(ChipAction, String)> = encoded.then(|| (ChipAction::ChooseFolder, text(SNAP_CHOOSE_FOLDER))).into_iter().collect();
    let reason = |failure: &CopyFailure| match failure {
        CopyFailure::Busy => text(SNAP_CLIPBOARD_BUSY),
        CopyFailure::Failed(_) => text(SNAP_CLIPBOARD_REFUSED),
    };
    let (title, detail, actions) = match (&outcome.copied, &outcome.saved) {
        (Ok(()), Some(Ok(path))) => (SNAP_COPIED_SAVED, note.unwrap_or_else(|| file_name(path)), opened(path)),
        (Ok(()), None) => (SNAP_COPIED, note.unwrap_or_else(|| text(SNAP_SAVE_OFF)), Vec::new()),
        (Ok(()), Some(Err(_))) => (SNAP_NOT_SAVED, text(SNAP_ON_CLIPBOARD), choose),
        (Err(failure), Some(Ok(path))) => {
            let folder = path.parent().map(file_name).unwrap_or_default();
            let detail = format!("{} {}", reason(failure), catalog.fill(SNAP_SAVED_TO, [&folder]));
            (SNAP_NOT_COPIED, detail, opened(path))
        }
        (Err(failure), None) => (SNAP_NOT_COPIED, format!("{} {}", reason(failure), text(SNAP_SAVE_OFF)), Vec::new()),
        (Err(_), Some(Err(_))) => (SNAP_NOT_SAVED, text(SNAP_NOT_COPIED_EITHER), choose),
    };
    ChipFace::Card { thumbnail: outcome.thumbnail, title: text(title), detail, actions }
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
    use super::{CaptureOutcome, capture_face};
    use crate::app::state::screen_tool::snap_save::SaveFailure;
    use crate::locale::Catalog;
    use crate::platform::CopyFailure;
    use crate::ui::{ChipAction, ChipFace};
    use std::path::PathBuf;

    fn saved() -> Option<Result<PathBuf, SaveFailure>> {
        Some(Ok(PathBuf::from(r"C:\Users\Someone\Pictures\Screenshots\Screenshot 2026-11-04 145203.png")))
    }

    fn outcome(copied: Result<(), CopyFailure>, saved: Option<Result<PathBuf, SaveFailure>>) -> CaptureOutcome {
        CaptureOutcome { copied, saved, hidden_app: None, fullscreen: false, thumbnail: Some((80, 45)) }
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
        assert_eq!(actions, [ChipAction::Open, ChipAction::ShowInFolder]);
        let (title, detail, actions) = lines(capture_face(&outcome(Ok(()), None), english));
        assert_eq!((title.as_str(), detail.as_str(), actions.len()), ("Copied", "Save captures is off.", 0));
        let refused = Some(Err(SaveFailure::NoSpace));
        let (title, detail, actions) = lines(capture_face(&outcome(Ok(()), refused.clone()), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Not saved", "It is on the clipboard."));
        assert_eq!(actions, [ChipAction::ChooseFolder], "never a silent loss");
        let (title, detail, _) = lines(capture_face(&outcome(Err(CopyFailure::Busy), saved()), english));
        assert_eq!((title.as_str(), detail.as_str()), ("Not copied", "The clipboard is busy. Saved to Screenshots."));
        let (title, _, actions) = lines(capture_face(&outcome(Err(CopyFailure::Failed(5)), refused), english));
        assert_eq!((title.as_str(), actions), ("Not saved", vec![ChipAction::ChooseFolder]));
        let unencoded = Some(Err(SaveFailure::NotEncoded));
        let (_, _, actions) = lines(capture_face(&outcome(Err(CopyFailure::Failed(0)), unencoded), english));
        assert!(actions.is_empty(), "nothing to save elsewhere");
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
}
