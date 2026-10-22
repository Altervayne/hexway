//! Start's words in every language measured with the real fonts: the default
//! band shows every chip with no "+N" in a shipped language, in both styles;
//! no menu row is wider than a menu grows; and the ask says why it asks on at
//! most two lines, its buttons within the dialog, the pseudo-locale included;
//! what reading the layout moved out of a tab fits the footer's line; and
//! the answer card's copy hint, whole beside its keycap, leaves the value
//! most of the card.

// -- Crate Imports --
use super::footer_line::BUTTONS_WIDTH;
use super::home::{CHIP_GAP, LABEL_CAP, chip_width};
use crate::config::LayoutNotice;
use crate::ui::start::layout_notice_words;
use super::menu_fit::{LABEL_END, LABEL_INSET, PADDING, WIDEST};
use crate::locale::{Catalog, PSEUDO_TAG, TextKey, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{KEY_ENTER, builtin_name, console_upper};
use crate::ui::start::START_SIZE;
use crate::ui::start::ask_layout::{DIALOG_PADDING, DIALOG_WIDTH};
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::start_copy::{ASK_CANCEL, ASK_RUN_ALL, ASK_RUN_ONCE, ASK_TRUST, ENTER_TO_COPY};
use crate::ui::start::start_menu_copy::{
    ADD_A_PAGE, DELETE_PAGE, DONE_EDITING, EDIT_START, ICON_AND_IMAGE, LOCK_LAYOUT, MOVE_LEFT, MOVE_RIGHT,
    NEW_TAB, NEW_TAB_PANEL, OPEN, OPEN_FILE_LOCATION, OPEN_FOLDER, PICKED_INTO_FOLDER, PIN_TO_START,
    REMOVE_FROM_FOLDER, REMOVE_TAB, REMOVE_TAB_PANEL, RENAME, RENAME_TAB, RESET_LAYOUT, RUN_AS_ADMINISTRATOR,
    UNPIN_FOLDER, UNPIN_FROM_START,
};

/// The band settings.ini starts with.
const DEFAULT_BAND: [&str; 4] = ["lock", "show_desktop", "snip", "settings"];
/// Why the ask asks, plainly and for something new.
const INTRO: TextKey = TextKey::new("trust.intro");
const INTRO_NEW: TextKey = TextKey::new("trust.intro_new");
/// The most lines why the ask asks takes.
const INTRO_LINES: usize = 2;

fn shipped() -> impl Iterator<Item = &'static Catalog> {
    offered_languages().map(|tag| Catalog::bundled(tag).expect("bundled"))
}

fn with_pseudo() -> impl Iterator<Item = &'static Catalog> {
    shipped().chain(Catalog::bundled(PSEUDO_TAG))
}

#[test]
fn the_default_band_shows_every_chip_in_both_styles() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = START_SIZE.width - SIDE_INSET * 2.0;
    for catalog in shipped() {
        for console in [false, true] {
            let style = if console {
                TextStyle::Label
            } else {
                TextStyle::Caption
            };
            let mut used = 0.0;
            for token in DEFAULT_BAND {
                let name = catalog.text(builtin_name(token).expect("a built-in"));
                let label = if console {
                    console_upper(name)
                } else {
                    name.to_owned()
                };
                let width = context.measure_text(&label, style).width;
                assert!(
                    width <= LABEL_CAP,
                    "{} {token} {style:?} {label:?} needs {width}, a chip has {LABEL_CAP}",
                    catalog.tag()
                );
                used += chip_width(30.0 + width + 12.0) + CHIP_GAP;
            }
            assert!(
                used - CHIP_GAP <= room,
                "{} console {console}: the band needs {}, has {room}",
                catalog.tag(),
                used - CHIP_GAP
            );
        }
    }
}

#[test]
fn every_start_menu_row_fits_a_menu() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = WIDEST - PADDING * 2.0 - LABEL_INSET - LABEL_END;
    let rows = [
        ADD_A_PAGE,
        DELETE_PAGE,
        DONE_EDITING,
        EDIT_START,
        ICON_AND_IMAGE,
        LOCK_LAYOUT,
        OPEN,
        OPEN_FILE_LOCATION,
        OPEN_FOLDER,
        PICKED_INTO_FOLDER,
        PIN_TO_START,
        REMOVE_FROM_FOLDER,
        RENAME,
        RESET_LAYOUT,
        RUN_AS_ADMINISTRATOR,
        UNPIN_FOLDER,
        UNPIN_FROM_START,
        NEW_TAB_PANEL,
        NEW_TAB,
        RENAME_TAB,
        MOVE_LEFT,
        MOVE_RIGHT,
        REMOVE_TAB,
        REMOVE_TAB_PANEL,
    ];
    let power = [
        TextKey::new("action.sleep"),
        TextKey::new("action.hibernate"),
        TextKey::new("action.restart"),
        TextKey::new("action.shut_down"),
    ];
    let account = [
        "start.account.change_name",
        "start.account.use_windows_name",
        "start.account.change_picture",
        "start.account.use_windows_picture",
        "start.account.windows_settings",
        "action.switch_user",
        "action.lock",
        "action.sign_out",
        "action.sign_out_question",
    ]
    .map(TextKey::new);
    let notes = [
        "start.account.turned_off",
        "start.account.remote_session",
        "start.account.picture_missing",
        "start.account.cannot_sleep",
        "start.account.power_button_sleeps",
    ]
    .map(TextKey::new);
    let keys: Vec<TextKey> = rows.into_iter().chain(power).chain(account).collect();
    // A row past the cap trims, so the pseudo-locale is not held to it.
    for catalog in shipped() {
        let styled = keys.iter().map(|key| (*key, TextStyle::Body));
        for (key, style) in styled.chain(notes.iter().map(|note| (*note, TextStyle::Caption))) {
            let text = catalog.text(key);
            let width = context.measure_text(text, style).width;
            assert!(
                width <= room,
                "{} {} {style:?} {text:?} needs {width}, a menu row has {room}",
                catalog.tag(),
                key.key()
            );
        }
    }
}

#[test]
fn the_ask_says_why_on_two_lines_and_its_buttons_fit() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = DIALOG_WIDTH - DIALOG_PADDING * 2.0;
    let body = |text: &str| context.measure_text(text, TextStyle::Body).width;
    let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
    for catalog in with_pseudo() {
        for key in [INTRO, INTRO_NEW] {
            let text = catalog.text(key);
            let lines = wrap(&body, text, room).len();
            assert!(
                lines <= INTRO_LINES,
                "{} {} {text:?} takes {lines} lines at {room}",
                catalog.tag(),
                key.key()
            );
        }
        for buttons in [
            vec![ASK_CANCEL, ASK_TRUST, ASK_RUN_ONCE],
            vec![ASK_CANCEL, ASK_RUN_ALL],
        ] {
            let needs: f32 = buttons
                .iter()
                .map(|key| caption(catalog.text(*key)).ceil() + 16.0 + 8.0)
                .sum::<f32>()
                - 8.0;
            assert!(
                needs <= room,
                "{} the ask's buttons need {needs}, have {room}",
                catalog.tag()
            );
        }
    }
}

#[test]
fn what_reading_moved_out_of_a_tab_fits_the_footer_line_as_a_page_spill_does() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = START_SIZE.width - SIDE_INSET * 2.0 - BUTTONS_WIDTH - 8.0;
    for catalog in shipped() {
        for count in [1, 99] {
            let notice = LayoutNotice { evicted: count, ..LayoutNotice::default() };
            let text = layout_notice_words(&notice).expect("said").render(catalog);
            let width = context.measure_text(&text, TextStyle::Caption).width;
            assert!(width <= room, "{} {text:?} needs {width}, the line has {room}", catalog.tag());
        }
    }
}

#[test]
fn the_answer_cards_copy_hint_stays_whole_and_leaves_the_value_room() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let card = START_SIZE.width - SIDE_INSET * 2.0 - 16.0;
    for catalog in shipped() {
        let hint = context.measure_text(catalog.text(ENTER_TO_COPY), TextStyle::Label).width;
        let keycap = context.measure_text(catalog.text(KEY_ENTER), TextStyle::Label).width + 16.0;
        let used = 16.0 + keycap + 8.0 + hint;
        assert!(
            used <= card / 2.0,
            "{} the hint and its keycap take {used} of a {card} card",
            catalog.tag()
        );
    }
}
