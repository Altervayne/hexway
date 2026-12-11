//! Start's words in every language measured with the real fonts: the default
//! side panel shows every name whole in a shipped language, the console's
//! French capitals apart; no menu row is wider than a menu grows; the ask
//! says why it asks on at most two lines, its buttons within the dialog, the
//! pseudo-locale included; what reading the layout moved, and what a short
//! screen shows away from home, fits the page bar beside its chip in at most
//! two lines, whole; the line under the name in the two-line head, whole; and
//! the answer card's copy hint, whole beside its keycap, leaves the value
//! most of the card.

// -- Crate Imports --
use crate::config::{AccountLayout, LayoutNotice, NotchSize};
use crate::ui::start::account::account_words::WINDOWS_ACCOUNT;
use crate::ui::start::account_head::HeadGeometry;
use crate::ui::start::layout_notice_words;
use super::menu_fit::{LABEL_END, LABEL_INSET, PADDING, WIDEST};
use crate::locale::{Catalog, PSEUDO_TAG, PluralKey, TextKey, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use super::open_in_converter::{ECHO_GAP, INSET_RIGHT, action_width};
use crate::ui::controls::{keycap_width, wrap};
use crate::ui::copy::{KEY_CTRL, KEY_ENTER, OPEN_FILE_LOCATION, builtin_name, console_upper};
use crate::ui::start::ask_layout::{DIALOG_PADDING, DIALOG_WIDTH};
use crate::ui::start::geometry::{COLUMN_WIDTH, SIDE_INSET};
use crate::ui::start::side_panel::{LABEL_LEFT, LABEL_RIGHT};
use crate::ui::start::start_copy::{
    ASK_CANCEL, ASK_RUN_ALL, ASK_RUN_ONCE, ASK_TRUST, ENTER_TO_COPY, OPEN_IN_CONVERTER, SHOW_PAGE, UNDO,
};
use crate::ui::start::start_menu_copy::{
    ADD_A_PAGE, ADD_TO_SIDE, DELETE_PAGE, DONE_EDITING, EDIT_START, ICON_AND_IMAGE, LOCK_LAYOUT, MOVE_LEFT, MOVE_RIGHT,
    NEW_TAB, NEW_TAB_PANEL, OPEN, OPEN_FOLDER, PICKED_INTO_FOLDER, PIN_TO_START,
    REMOVE_FROM_FOLDER, REMOVE_FROM_SIDE, REMOVE_TAB, REMOVE_TAB_PANEL, RENAME, RENAME_TAB, RESET_LAYOUT, RUN_AS_ADMINISTRATOR,
    UNPIN_FOLDER, UNPIN_FROM_START, UPDATE_TILE,
};

/// An app's usual name, as a row naming it shows it; a longer one trims.
const USUAL_APP: &str = "Media Player";

/// The actions the default side panel names.
const DEFAULT_ACTIONS: [&str; 7] =
    ["user_folder", "downloads", "this_pc", "file_explorer", "control_panel", "run_dialog", "settings"];
/// Tiles in rows this screen does not show.
const FITTED: PluralKey<1> = PluralKey::new("start.layout.fitted", ["page"]);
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
fn the_default_side_panel_names_show_whole_in_premium_and_english_console() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = LABEL_RIGHT - LABEL_LEFT;
    for catalog in shipped() {
        // French capitals may trim in the console style; the tip names them.
        let styles: &[bool] = if catalog.tag() == "en" { &[false, true] } else { &[false] };
        for console in styles {
            let style = if *console { TextStyle::Label } else { TextStyle::Body };
            for token in DEFAULT_ACTIONS {
                let name = catalog.text(builtin_name(token).expect("a built-in"));
                let label = if *console { console_upper(name) } else { name.to_owned() };
                let width = context.measure_text(&label, style).width;
                assert!(
                    width <= room,
                    "{} {token} {style:?} {label:?} needs {width}, a row has {room}",
                    catalog.tag()
                );
            }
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
        ADD_TO_SIDE,
        REMOVE_FROM_SIDE,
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
        let update = catalog.fill(UPDATE_TILE, [USUAL_APP]);
        let width = context.measure_text(&update, TextStyle::Body).width;
        assert!(width <= room, "{} {update:?} needs {width}, a menu row has {room}", catalog.tag());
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
fn what_reading_moved_and_what_shows_away_from_home_fit_the_page_bar_line() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for catalog in shipped() {
        let chip = |key| (context.measure_text(catalog.text(key), TextStyle::CaptionStrong).width + 16.0).ceil();
        for count in [1, 99] {
            let notice = LayoutNotice { evicted: count, ..LayoutNotice::default() };
            let evicted = layout_notice_words(&notice).expect("said").render(catalog);
            let fitted = catalog.count(FITTED, count, ["12"]);
            for (text, beside) in [(evicted, UNDO), (fitted, SHOW_PAGE)] {
                let room = COLUMN_WIDTH - SIDE_INSET * 2.0 - chip(beside) - 8.0;
                let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
                let lines = wrap(&caption, &text, room);
                assert!(lines.len() <= 2, "{} {text:?} takes {} lines at {room}", catalog.tag(), lines.len());
                assert_eq!(lines.join(" "), text, "never trimmed");
            }
        }
    }
}

#[test]
fn the_answer_cards_open_in_converter_action_stays_whole_and_leaves_the_echo_room() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let card = COLUMN_WIDTH - SIDE_INSET * 2.0 - 16.0;
    for catalog in shipped() {
        let label = context.measure_text(catalog.text(OPEN_IN_CONVERTER), TextStyle::Label).width.ceil();
        let chord = format!("{}+{}", catalog.text(KEY_CTRL), catalog.text(KEY_ENTER));
        let keycap = keycap_width(context.measure_text(&chord, TextStyle::Label).width);
        let used = action_width(label, keycap) + INSET_RIGHT + ECHO_GAP;
        assert!(
            used <= card * 0.6,
            "{} the action takes {used} of a {card} card, leaving the echo too little",
            catalog.tag()
        );
    }
}

#[test]
fn the_line_under_the_name_in_the_two_line_head_shows_whole_in_every_language_and_style() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let room = HeadGeometry::of(AccountLayout::TwoLines, NotchSize::Medium, 0.0, 600.0).name.expect("a name").rect.width();
    for catalog in shipped() {
        let words = catalog.text(WINDOWS_ACCOUNT);
        for (text, style) in [(words.to_owned(), TextStyle::Caption), (console_upper(words), TextStyle::Label)] {
            let width = context.measure_text(&text, style).width;
            assert!(width <= room, "{} {text:?} needs {width}, the name's room is {room}", catalog.tag());
        }
    }
}

#[test]
fn the_answer_cards_copy_hint_stays_whole_and_leaves_the_value_room() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let card = COLUMN_WIDTH - SIDE_INSET * 2.0 - 16.0;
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
