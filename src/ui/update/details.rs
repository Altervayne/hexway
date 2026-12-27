//! What the window with an update's notes says: which version, which one is
//! running or since when, the notes as they were published, and what can be
//! decided there.

// -- Crate Imports --
use super::card_words::CardButton;
use super::facts::UpdateAct;
use super::shown::{DetailsKind, DetailsShown};
use super::words::{CLOSE, DOWNLOAD_PAGE, LATER, UPDATE, WHAT_IS_NEW, day_words, moment_words, read_day};
use crate::calendar::CivilDate;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::render::LogicalSize;

pub const DETAILS_TITLE: TextKey = TextKey::new("update.window.title");
const HEADING: TemplateKey<1> = TemplateKey::new("update.window.heading", ["version"]);
const HAVE: TemplateKey<2> = TemplateKey::new("update.window.have", ["running", "date"]);
const INSTALLED: TemplateKey<2> = TemplateKey::new("update.window.installed", ["when", "date"]);
const NOTES_LANGUAGE: TextKey = TextKey::new("update.window.notes_language");
const NO_NOTES: TextKey = TextKey::new("update.window.no_notes");
const SKIP: TextKey = TextKey::new("update.window.skip");
const SKIPPED: TextKey = TextKey::new("update.window.skipped");

/// The language the notes are written in.
const NOTES_IN: &str = "en";

/// The window's width, its tallest, its height with no notes, and what it
/// leaves free of a short screen.
pub(in crate::ui) const DETAILS_WIDTH: f32 = 560.0;
const TALLEST: f32 = 620.0;
const WITHOUT_NOTES: f32 = 300.0;
const LEFT_FREE: f32 = 32.0;

/// The window's words and buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailsFace {
    /// The window's name.
    pub title: String,
    pub(in crate::ui) heading: String,
    pub(in crate::ui) line: String,
    /// The language of the notes, when it is not the one shown.
    pub(in crate::ui) language: Option<String>,
    /// The notes, or the words for none.
    pub(in crate::ui) notes: Result<String, String>,
    pub(in crate::ui) skipped: Option<String>,
    pub(in crate::ui) left: Option<CardButton>,
    pub(in crate::ui) right: Vec<CardButton>,
}

/// The window's size on a screen `room` DIPs high.
pub fn details_size(face: &DetailsFace, room: f32) -> LogicalSize {
    let height = if face.notes.is_ok() { TALLEST } else { WITHOUT_NOTES };
    LogicalSize { width: DETAILS_WIDTH, height: height.min(room - LEFT_FREE) }
}

/// The window for `shown`, on the day `today`.
pub fn details_face(shown: DetailsShown<'_>, today: CivilDate, catalog: &Catalog) -> DetailsFace {
    let button = |act, label: TextKey| CardButton { act, label: catalog.text(label).to_owned(), accent: false };
    let accent = |act, label| CardButton { accent: true, ..button(act, label) };
    let close = || button(UpdateAct::CloseDetails, CLOSE);
    let notice = shown.notice;
    // A day that does not read is shown as it was written.
    let released = read_day(&notice.date).map_or_else(|| notice.date.clone(), |day| day_words(catalog, day));
    let has_notes = !notice.notes.trim().is_empty();
    let mut face = DetailsFace {
        title: catalog.text(DETAILS_TITLE).to_owned(),
        heading: catalog.fill(HEADING, [&notice.version.to_string()]),
        line: String::new(),
        language: (has_notes && catalog.tag() != NOTES_IN).then(|| catalog.text(NOTES_LANGUAGE).to_owned()),
        notes: if has_notes { Ok(notice.notes.clone()) } else { Err(catalog.text(NO_NOTES).to_owned()) },
        skipped: None,
        left: None,
        right: vec![close()],
    };
    match shown.kind {
        DetailsKind::Installed { at } => {
            face.title = catalog.text(WHAT_IS_NEW).to_owned();
            face.line = catalog.fill(INSTALLED, [&moment_words(catalog, at, today), &released]);
        }
        DetailsKind::Offered { running, skipped, updates_itself, under_way } => {
            face.line = catalog.fill(HAVE, [&running.to_string(), &released]);
            if under_way {
                return face;
            }
            if skipped {
                face.skipped = Some(catalog.text(SKIPPED).to_owned());
            } else {
                face.left = Some(button(UpdateAct::Skip, SKIP));
            }
            // Without a card, Later would put nothing off.
            let first = if skipped || !updates_itself { close() } else { button(UpdateAct::Later, LATER) };
            let go = match updates_itself {
                true => accent(UpdateAct::Update, UPDATE),
                false => accent(UpdateAct::DownloadPage, DOWNLOAD_PAGE),
            };
            face.right = vec![first, go];
        }
    }
    face
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{details_face, details_size};
    use crate::config::UpdateNotice;
    use crate::locale::Catalog;
    use crate::ui::update::sample_tests::{AT, notice, version};
    use crate::ui::update::UpdateAct;
    use crate::ui::update::shown::{DetailsKind, DetailsShown};

    fn offered(skipped: bool, updates_itself: bool, under_way: bool) -> DetailsKind {
        DetailsKind::Offered { running: version("1.4.0"), skipped, updates_itself, under_way }
    }

    fn acts(kind: DetailsKind) -> Vec<UpdateAct> {
        let notice = notice("1.4.1");
        let face = details_face(DetailsShown { notice: &notice, kind }, AT.day, Catalog::english());
        face.left.iter().chain(&face.right).map(|button| button.act).collect()
    }

    #[test]
    fn each_window_offers_what_can_be_decided_there() {
        use UpdateAct::{CloseDetails, DownloadPage, Later, Skip, Update};
        assert_eq!(acts(offered(false, true, false)), [Skip, Later, Update]);
        assert_eq!(acts(offered(true, true, false)), [CloseDetails, Update]);
        assert_eq!(acts(offered(false, false, false)), [Skip, CloseDetails, DownloadPage]);
        assert_eq!(acts(offered(false, true, true)), [CloseDetails], "nothing to decide while it runs");
        assert_eq!(acts(DetailsKind::Installed { at: AT }), [CloseDetails]);
    }

    #[test]
    fn the_window_says_which_version_since_when_and_in_which_language() {
        let french = Catalog::bundled("fr").expect("bundled");
        let offer = notice("1.4.1");
        let shown = |offer, kind, catalog| details_face(DetailsShown { notice: offer, kind }, AT.day, catalog);
        let face = shown(&offer, offered(false, true, false), Catalog::english());
        assert_eq!((face.title.as_str(), face.heading.as_str()), ("Hexway update", "Hexway 1.4.1"));
        assert_eq!((face.line.as_str(), &face.language), ("You have 1.4.0  -  Released 12 January 2027", &None));
        let after = shown(&offer, DetailsKind::Installed { at: AT }, french);
        assert_eq!(after.line, "Install\u{e9} aujourd'hui \u{e0} 14:20  -  Publi\u{e9} le 12 janvier 2027");
        assert!(after.language.is_some());
        let bare = UpdateNotice { notes: " \n".to_owned(), ..notice("1.4.1") };
        let none = shown(&bare, offered(false, true, false), french);
        assert!(none.notes.is_err() && none.language.is_none());
        assert_eq!((details_size(&none, 900.0).height, details_size(&face, 900.0).height), (300.0, 620.0));
        assert_eq!(details_size(&face, 500.0).height, 468.0, "a short screen");
    }
}
