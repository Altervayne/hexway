//! The window menu's Watch rows in every language, the pseudo-locale
//! included, measured with the real fonts: "Watch...", "Stop watching", the
//! two choices, the windows' header and Back fit a menu row whole, and the
//! choices' header trims only the window's name; in the shipped languages a
//! watched window's row leaves its title room and the console line fits.

// -- Crate Imports --
use super::flyout_fit::{LABEL_END, LABEL_INSET, MENU_WIDEST};
use super::rows::PADDING;
use crate::locale::{Catalog, PSEUDO_TAG, TemplateKey, TextKey, offered_languages};
use crate::render::{RenderDevice, TextStyle};

const ROWS: [TextKey; 6] = [
    TextKey::new("watch.menu"),
    TextKey::new("watch.stop"),
    TextKey::new("watch.until_closes"),
    TextKey::new("watch.until_title"),
    TextKey::new("watch.pick"),
    TextKey::new("watch.back"),
];
const STOP_TITLE: TemplateKey<1> = TemplateKey::new("watch.stop_title", ["title"]);
const TITLE_NOTE: TextKey = TextKey::new("watch.title_note");
const HEADER: TemplateKey<1> = TemplateKey::new("watch.header", ["name"]);

#[test]
fn the_watch_rows_fit_a_menu_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = MENU_WIDEST - PADDING * 2.0 - LABEL_INSET - LABEL_END;
    for tag in offered_languages().chain([PSEUDO_TAG]) {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for key in ROWS {
            let label = catalog.text(key);
            let width = context.measure_text(label, TextStyle::Body).width;
            assert!(width <= room, "{tag} {label:?}: {width} in {room}");
        }
        if tag != PSEUDO_TAG {
            let stop = catalog.fill(STOP_TITLE, [""]);
            let width = context.measure_text(&stop, TextStyle::Body).width;
            assert!(width <= room / 2.0, "{tag} {stop:?} leaves the title too little room");
            let note = catalog.text(TITLE_NOTE);
            let width = context.measure_text(note, TextStyle::Caption).width + 8.0;
            assert!(width <= MENU_WIDEST - PADDING * 2.0, "{tag} {note:?}: {width}");
        }
        let frame = catalog.fill(HEADER, [""]);
        let width = context.measure_text(&frame, TextStyle::Caption).width;
        assert!(width <= room / 2.0, "{tag} {frame:?} leaves the name too little room");
    }
}

#[test]
fn the_watch_choices_grow_until_the_console_line_fits_whole() {
    use super::flyout::{FlyoutKind, WindowFlyout};
    use super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::ui::MenuAction;
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let action = |action, key| FlyoutRow::Action {
            action,
            label: catalog.text(key).to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        };
        let note = catalog.text(TITLE_NOTE).to_owned();
        let rows = vec![
            action(MenuAction::WatchUntilCloses(1), ROWS[2]),
            action(MenuAction::WatchUntilTitle(1), ROWS[3]),
            FlyoutRow::Note { text: note.clone() },
            action(MenuAction::WatchBack, ROWS[5]),
        ];
        let mut flyout = WindowFlyout::new(FlyoutKind::Menu, rows, BarStyle::Premium, None, catalog);
        flyout.fit_text(&|text, style| context.measure_text(text, style).width);
        let needed = context.measure_text(&note, TextStyle::Caption).width + PADDING * 2.0 + 8.0;
        assert!(flyout.fitted.width >= needed, "{tag}: {} for {needed}", flyout.fitted.width);
    }
}
