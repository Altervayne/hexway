//! The window menu's words in every language, the pseudo-locale included,
//! measured with the real fonts: no row is wider than a menu grows (the
//! volume's and the media controls' rows with a usual player's name too), a
//! confirm's question and a row's note wrap within their lines with nothing
//! dropped (a long name trims, the question around it stays whole), and the
//! confirm's two buttons fit side by side or stacked.

// -- Crate Imports --
use super::flyout::{FlyoutKind, MARGIN, RowConfirm, WindowFlyout};
use super::flyout_fit::{LABEL_END, LABEL_INSET, MENU_WIDEST, NOTE_LINES, QUESTION_LINES};
use super::menu_action::MenuAction;
use super::rows::{FlyoutRow, PADDING, ROW};
use crate::config::BarStyle;
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{
    ADMINISTRATOR_ONLY_WINDOW, ADMINISTRATOR_SOME, CLOSE_ALL, CLOSE_ALL_QUESTION, CLOSE_WINDOW,
    GO_TO_PLAYER, HEXWAY_SETTINGS, HIDDEN_FULL, HIDE_PLAYER, NEW_WINDOW, OPEN_FILE_LOCATION, PIN_NO_PROGRAM,
    PIN_TO_BAR, PIN_TO_DOCK, PIN_TO_START, PIN_WITH_OPTIONS, Phrase, SOUND_SETTINGS, TASK_MANAGER, UNPIN_FROM_BAR, UNPIN_FROM_DOCK,
    UPDATE_PIN, VOLUME_MIXER,
};

/// A window title a question names, as a placeholder's worst case, and one
/// far past what a question can hold.
const LONG_NAME: &str = "Quarterly report - final";
const NINETY: &str =
    "Quarterly report for the north region, final draft, reviewed by legal and finance, v12";
/// The most windows a count is checked at.
const MANY: usize = 999;
/// A player's usual name, as the media controls' menu names it; a longer
/// one trims.
const PLAYER: &str = "Media Player";
/// The mark a trimmed name ends with.
const TRIM_MARK: char = '\u{2026}';

fn row(label: String, note: Option<String>, confirm: Option<Phrase>) -> FlyoutRow {
    FlyoutRow::Action {
        action: MenuAction::CloseWindow,
        label,
        note,
        separated: false,
        confirm,
        access: None,
    }
}

#[test]
fn the_window_menu_fits_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    let catalogs = offered_languages()
        .chain([PSEUDO_TAG])
        .map(|tag| Catalog::bundled(tag).expect("bundled"));
    for catalog in catalogs {
        let tag = catalog.tag();
        let labels: Vec<String> = [
            TASK_MANAGER,
            HEXWAY_SETTINGS,
            CLOSE_WINDOW,
            PIN_TO_BAR,
            UNPIN_FROM_BAR,
            PIN_TO_DOCK,
            UNPIN_FROM_DOCK,
            PIN_TO_START,
            OPEN_FILE_LOCATION,
            NEW_WINDOW,
            SOUND_SETTINGS,
            VOLUME_MIXER,
        ]
        .iter()
        .map(|key| catalog.text(*key).to_owned())
        .chain([1, 2, MANY].map(|count| catalog.count(CLOSE_ALL, count, [])))
        .chain([GO_TO_PLAYER, HIDE_PLAYER, UPDATE_PIN].map(|key| catalog.fill(key, [PLAYER])))
        .collect();
        let question = |name: &str| Phrase::counted(CLOSE_ALL_QUESTION, MANY).with("name", name);
        let notes = [
            catalog.text(ADMINISTRATOR_ONLY_WINDOW).to_owned(),
            catalog.count(ADMINISTRATOR_SOME, MANY, []),
            catalog.text(HIDDEN_FULL).to_owned(),
            catalog.text(PIN_NO_PROGRAM).to_owned(),
            catalog.text(PIN_WITH_OPTIONS).to_owned(),
        ];
        let mut rows: Vec<FlyoutRow> = labels
            .iter()
            .map(|label| row(label.clone(), None, None))
            .collect();
        let asks = rows.len();
        rows.push(row(labels[0].clone(), None, Some(question(LONG_NAME))));
        rows.push(row(labels[0].clone(), None, Some(question(NINETY))));
        rows.push(row(
            labels[0].clone(),
            None,
            Some(question(&NINETY.repeat(3))),
        ));
        rows.extend(
            notes
                .iter()
                .map(|note| row(labels[0].clone(), Some(note.clone()), None)),
        );
        let mut flyout =
            WindowFlyout::new(FlyoutKind::Menu, rows, BarStyle::Premium, None, catalog);
        flyout.fit_text(&measure);
        let width = flyout.fitted.width;
        let room = width - PADDING * 2.0 - LABEL_INSET - LABEL_END;
        for label in &labels {
            let needs = measure(label, TextStyle::Body);
            assert!(
                PADDING * 2.0 + LABEL_INSET + needs + LABEL_END <= MENU_WIDEST,
                "{tag} {label:?} Body needs {needs}, a menu row has {}",
                MENU_WIDEST - PADDING * 2.0 - LABEL_INSET - LABEL_END
            );
        }
        let caption = |text: &str| measure(text, TextStyle::Caption);
        // The usual name fits whole; a ninety-character one trims, and the
        // question ends as it would with no name at all.
        let whole = question(LONG_NAME).render(catalog);
        assert_eq!(
            flyout.fitted.questions[asks].join(" "),
            wrap(&caption, &whole, room).join(" "),
            "{tag}: the usual name was trimmed"
        );
        let fitted = &flyout.fitted.questions[asks + 1];
        let joined = fitted.join(" ");
        let whole = wrap(&caption, &question(NINETY).render(catalog), room).join(" ");
        let ending = question("").render(catalog);
        let tail: String = ending.chars().rev().take(4).collect();
        assert!(
            fitted.len() <= QUESTION_LINES
                && (joined == whole || joined.contains(TRIM_MARK))
                && joined.chars().rev().take(4).collect::<String>() == tail,
            "{tag}: {fitted:?}"
        );
        let past = &flyout.fitted.questions[asks + 2];
        assert!(
            past.len() <= QUESTION_LINES && past.join(" ").contains(TRIM_MARK),
            "{tag}: {past:?}"
        );
        for note in &notes {
            let lines = wrap(&caption, note, room).len();
            assert!(
                lines <= NOTE_LINES,
                "{tag} {note:?} takes {lines} lines at {room}"
            );
        }
        let (accept, cancel) = (flyout.fitted.accept.1, flyout.fitted.cancel.1);
        let inner = width - PADDING * 2.0;
        assert!(
            accept.max(cancel) <= inner,
            "{tag} the confirm's buttons {accept} and {cancel} in {inner}"
        );
    }
}

#[test]
fn a_menu_keeps_the_same_padding_below_its_rows_as_above_with_or_without_a_confirm() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for style in [BarStyle::Premium, BarStyle::Console] {
            let rows = vec![
                row(catalog.text(CLOSE_WINDOW).to_owned(), None, None),
                row(catalog.text(PIN_TO_BAR).to_owned(), None, None),
                row(
                    catalog.count(CLOSE_ALL, 3, []),
                    None,
                    Some(Phrase::counted(CLOSE_ALL_QUESTION, 3).with("name", LONG_NAME)),
                ),
            ];
            let mut flyout = WindowFlyout::new(FlyoutKind::Menu, rows, style, None, catalog);
            flyout.fit_text(&measure);
            let size = flyout.size();
            assert_eq!(
                size.height,
                MARGIN * 2.0 + PADDING * 2.0 + 3.0 * ROW,
                "{tag} {style:?}: the rows and the padding, nothing more"
            );
            let boxes = flyout.boxes();
            let (first, last) = (boxes[0].1, boxes[boxes.len() - 1].1);
            assert_eq!(first.top - MARGIN, PADDING, "{tag} {style:?} top");
            assert_eq!(size.height - MARGIN - last.bottom, PADDING, "{tag} {style:?} bottom");
            flyout.confirm = Some(RowConfirm {
                row: 2,
                question: String::new(),
                arming: crate::ui::start::Arming::begin(std::time::Instant::now(), false),
                shifted: false,
            });
            let size = flyout.size();
            let last = flyout.boxes()[2].1;
            assert_eq!(size.height - MARGIN - last.bottom, PADDING, "{tag} {style:?} confirming");
        }
    }
}
