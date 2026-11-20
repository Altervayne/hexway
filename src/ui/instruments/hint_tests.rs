//! The hint list under a screen tool's bar, measured with the real fonts:
//! its items are the ones the shortcut tables name for the tool and mode, in
//! the table's order; a narrow screen takes words before items, and Esc and
//! the main gesture stay; the plate sits under the bar centred, the same
//! for both tools; and the link is a control of the bar.

// -- Crate Imports --
use super::bar_state::{BarPlaced, BarState};
use super::hint_items::{HintFor, hint_items, words_of};
use super::hint_list::{ALL_KEYS, BarHint, ItemSize, fit, item_size, place_hint, place_note};
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect, RenderDevice, TextStyle};
use crate::screen_tools::Mode;
use crate::shortcuts::{POINTER_KEYS, TOOL_KEYS};
use crate::ui::hexpick::{PickControl, pick_control};
use crate::ui::hexspan::{SpanControl, span_control};

/// Hexspan's list in `mode`, snapping remembered on and Ctrl up.
const fn span(mode: Mode) -> HintFor {
    HintFor::Span { mode, snapping: true, control: false }
}

const TOOLS: [HintFor; 4] = [span(Mode::Spacing), span(Mode::Line), span(Mode::Box), HintFor::Pick];

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

fn labels(tool: HintFor, catalog: &Catalog) -> Vec<&str> {
    hint_items(tool, catalog).iter().map(|item| item.label).collect()
}

fn sizes_of(tool: HintFor, catalog: &Catalog, measure: &dyn Fn(&str, TextStyle) -> f32) -> Vec<ItemSize> {
    hint_items(tool, catalog).iter().map(|item| item_size(measure, item)).collect()
}

fn measuring() -> impl Fn(&str, TextStyle) -> f32 {
    let device = RenderDevice::new().expect("a render device");
    move |text, style| device.text_core().measure_context().measure_text(text, style).width
}

// ###############################
// # The list follows the tables #
// ###############################

#[test]
fn each_tool_and_mode_lists_what_the_tables_name_for_it_in_the_tables_order() {
    let english = Catalog::english();
    let spacing = ["Cancel", "Copy", "Move 1 px", "Move 10 px", "Next mode", "Snap", "Loupe"];
    assert_eq!(labels(span(Mode::Spacing), english), spacing);
    let line = ["Cancel", "Measure", "Copy", "Move 1 px", "Next mode", "Snap", "Hold to skip snap"];
    assert_eq!(labels(span(Mode::Line), english), line);
    let boxed = ["Cancel", "Measure a box", "Copy", "Move 1 px", "Next mode", "Snap", "Hold to skip snap"];
    assert_eq!(labels(span(Mode::Box), english), boxed);
    let pick = ["Cancel", "Pick", "Move 1 px", "Move 10 px", "Refresh", "Pick more"];
    assert_eq!(labels(HintFor::Pick, english), pick);
}

#[test]
fn an_item_draws_the_first_chord_of_its_entry_and_a_gesture_as_a_mouse_chip() {
    let english = Catalog::english();
    let parts = |tool, label: &str| {
        let item = hint_items(tool, english).into_iter().find(|item| item.label == label).expect("listed");
        item.parts.into_iter().map(|part| (part.text, part.pointer.is_some())).collect::<Vec<_>>()
    };
    let text = |words: &[(&str, bool)]| words.iter().map(|(text, mouse)| ((*text).to_owned(), *mouse)).collect::<Vec<_>>();
    assert_eq!(parts(span(Mode::Spacing), "Cancel"), text(&[("Esc", false)]));
    assert_eq!(parts(span(Mode::Line), "Copy"), text(&[("Enter", false)]));
    assert_eq!(parts(span(Mode::Spacing), "Move 10 px"), text(&[("Shift", false), ("Arrows", false)]));
    assert_eq!(parts(span(Mode::Spacing), "Copy"), text(&[("Click", true)]));
    assert_eq!(parts(span(Mode::Line), "Measure"), text(&[("Drag", true)]));
    assert_eq!(parts(span(Mode::Line), "Hold to skip snap"), text(&[("Ctrl", false)]));
    assert_eq!(parts(HintFor::Pick, "Pick more"), text(&[("Shift", false), ("Click", true)]));
}

#[test]
fn the_ctrl_item_follows_the_remembered_mode_is_lit_while_held_and_is_listed_only_where_ends_snap() {
    let english = Catalog::english();
    let ctrl = |mode, snapping, control| {
        let items = hint_items(HintFor::Span { mode, snapping, control }, english);
        items.into_iter().find(|item| item.parts.iter().any(|part| part.text == "Ctrl")).map(|item| (item.label.to_owned(), item.lit))
    };
    let words = |snapping, control| ctrl(Mode::Line, snapping, control);
    assert_eq!(words(true, false), Some(("Hold to skip snap".to_owned(), false)));
    assert_eq!(words(true, true), Some(("Snapping is off while held".to_owned(), true)));
    assert_eq!(words(false, false), Some(("Hold to snap".to_owned(), false)));
    assert_eq!(words(false, true), Some(("Snapping is on while held".to_owned(), true)));
    assert_eq!(ctrl(Mode::Box, true, false), Some(("Hold to skip snap".to_owned(), false)));
    assert_eq!(ctrl(Mode::Spacing, true, false), None, "Spacing has no end to snap");
}

#[test]
fn every_entry_with_a_hint_has_words_in_both_languages_and_a_short_form_is_shorter() {
    let ids = TOOL_KEYS.iter().filter(|def| def.hint.is_some()).map(|def| def.id);
    let ids = ids.chain(POINTER_KEYS.iter().filter(|key| key.hint.is_some()).map(|key| key.id));
    for id in ids {
        let (label, short) = words_of(id).unwrap_or_else(|| panic!("{id} has a hint and no words"));
        for catalog in [Catalog::english(), french()] {
            assert!(!catalog.text(label).is_empty(), "{id}");
            if let Some(short) = short {
                let (long, brief) = (catalog.text(label), catalog.text(short));
                assert!(brief.chars().count() < long.chars().count(), "{id}: {brief:?} is not shorter than {long:?}");
            }
        }
    }
}

// ###########################
// # Fitting a narrow screen #
// ###########################

fn size(full: f32, short: Option<f32>, priority: u8) -> ItemSize {
    ItemSize { full, short, priority }
}

#[test]
fn a_tight_list_shortens_the_weakest_labels_before_it_drops_any_item() {
    let sizes = [size(100.0, None, 0), size(100.0, Some(60.0), 1), size(100.0, Some(60.0), 2)];
    let kept = |room| fit(&sizes, 40.0, room).shown;
    assert_eq!(kept(380.0), [(0, false), (1, false), (2, false)]);
    assert_eq!(kept(330.0), [(0, false), (1, false), (2, true)], "the weakest is shortened first");
    assert_eq!(kept(290.0), [(0, false), (1, true), (2, true)]);
    assert_eq!(kept(250.0), [(0, false), (1, false)], "then the weakest goes and the words come back");
    assert_eq!(kept(220.0), [(0, false), (1, true)], "shortened again only where the rest needs it");
    assert_eq!(kept(10.0), [(0, false)], "an item of priority 0 never goes");
}

#[test]
fn among_equal_priorities_the_last_item_goes_first_and_the_link_needs_room_after_the_list() {
    let sizes = [size(100.0, None, 0), size(100.0, None, 3), size(100.0, None, 3)];
    assert_eq!(fit(&sizes, 40.0, 260.0).shown, [(0, false), (1, false)]);
    let roomy = fit(&sizes, 40.0, 450.0);
    assert!(roomy.link, "the whole list and the link fit");
    assert_eq!(roomy.width, 16.0 + 300.0 + 50.0 + 25.0 + 40.0);
    let tight = fit(&sizes, 40.0, 380.0);
    assert!(!tight.link && tight.shown.len() == 3, "the list fits, the link does not");
    assert_eq!(tight.width, 16.0 + 300.0 + 50.0);
}

#[test]
fn at_960_760_and_1280_esc_and_the_main_gesture_stay_and_what_goes_goes_from_the_lowest_priority() {
    let measure = measuring();
    for catalog in [Catalog::english(), french()] {
        for tool in TOOLS {
            let items = hint_items(tool, catalog);
            let sizes = sizes_of(tool, catalog, &measure);
            for width in [400.0, 760.0, 960.0, 1280.0] {
                let fitted = fit(&sizes, 60.0, width - 48.0);
                let kept: Vec<usize> = fitted.shown.iter().map(|(index, _)| *index).collect();
                for (index, item) in items.iter().enumerate().filter(|(_, item)| item.priority == 0) {
                    assert!(kept.contains(&index), "{} {tool:?} at {width}: {:?} stays", catalog.tag(), item.label);
                }
                assert_eq!(kept.first(), Some(&0), "Esc leads");
                let dropped = (0..items.len()).filter(|index| !kept.contains(index));
                for gone in dropped.clone() {
                    for stays in &kept {
                        assert!(items[gone].priority >= items[*stays].priority, "{tool:?} at {width}: weakest goes first");
                    }
                    assert!(fitted.width <= width - 48.0, "{tool:?} at {width}: what is left fits");
                }
            }
        }
    }
}

#[test]
fn english_spacing_fits_whole_with_its_link_at_960_and_1280_and_gives_up_words_not_items_at_760() {
    let measure = measuring();
    let english = Catalog::english();
    let tool = span(Mode::Spacing);
    let sizes = sizes_of(tool, english, &measure);
    let link = measure("All keys", TextStyle::Caption).ceil();
    for width in [960.0, 1280.0] {
        let whole = fit(&sizes, link, width - 48.0);
        assert!(whole.link && whole.shown.iter().all(|(_, short)| !short) && whole.shown.len() == 7, "{width}");
    }
    let narrow = fit(&sizes, link, 760.0 - 48.0);
    assert_eq!(narrow.shown.len(), 7, "nothing is dropped while words can be shortened");
    assert!(narrow.shown.iter().any(|(_, short)| *short) && !narrow.link, "{narrow:?}");
    assert!(narrow.width <= 760.0 - 48.0);
}

#[test]
fn in_french_at_760_what_is_dropped_makes_room_for_the_words_that_come_back() {
    let measure = measuring();
    let catalog = french();
    for tool in [span(Mode::Spacing), HintFor::Pick] {
        let sizes = sizes_of(tool, catalog, &measure);
        let fitted = fit(&sizes, 0.0, 760.0 - 48.0);
        assert!(fitted.shown.len() < sizes.len(), "{tool:?}: French at 760 drops an item");
        assert!(fitted.width <= 760.0 - 48.0);
        for (index, short) in &fitted.shown {
            let saved = sizes[*index].short.map_or(0.0, |short| sizes[*index].full - short);
            assert!(!*short || fitted.width + saved > 760.0 - 48.0, "{tool:?}: a label shortened for no need");
        }
    }
}

// ##########################
// # The plate and the link #
// ##########################

fn plate(left: f32, right: f32) -> LogicalRect {
    LogicalRect { left, top: 16.0, right, bottom: 60.0 }
}

#[test]
fn the_plate_sits_six_dip_under_the_bar_centred_and_24_tall_for_both_tools_and_the_warning() {
    let measure = measuring();
    let english = Catalog::english();
    for bar in [plate(300.0, 660.0), plate(420.0, 540.0)] {
        let spacing = hint_items(span(Mode::Spacing), english);
        let pick = hint_items(HintFor::Pick, english);
        let keys = |items| BarHint::Keys { items, link: "All keys" };
        let hints = [keys(&spacing), keys(&pick), BarHint::Warning("Measures one screen at a time.")];
        for hint in hints {
            let (rect, _) = place_hint(&measure, &hint, bar, 960.0);
            assert_eq!((rect.top, rect.bottom - rect.top), (bar.bottom + 6.0, 24.0));
            assert!(((rect.left + rect.right) - (bar.left + bar.right)).abs() <= 1.0, "centred on the bar");
        }
    }
}

#[test]
fn a_bar_without_the_link_lays_out_no_link_and_its_plate_is_no_wider_than_its_keys() {
    let measure = measuring();
    let items = hint_items(HintFor::Pick, Catalog::english());
    let bar = plate(300.0, 660.0);
    let no_link = BarState::without_link();
    assert_eq!(no_link.link_words("All keys"), "");
    assert_eq!(BarState::default().link_words("All keys"), "All keys");
    let (without, laid) = place_hint(&measure, &BarHint::Keys { items: &items, link: "" }, bar, 1280.0);
    assert!(laid.link.is_none(), "no settings window opens from a module's own program");
    let (with, _) = place_hint(&measure, &BarHint::Keys { items: &items, link: "All keys" }, bar, 1280.0);
    assert!(without.width() < with.width());
}

#[test]
fn the_link_is_a_control_of_the_bar_and_a_press_on_the_plate_is_the_bars_without_one() {
    let measure = measuring();
    let items = hint_items(span(Mode::Spacing), Catalog::english());
    let hint = BarHint::Keys { items: &items, link: "All keys" };
    let bar = plate(300.0, 660.0);
    let (rect, laid) = place_hint(&measure, &hint, bar, 1280.0);
    let link = laid.link.expect("the link fits at 1280");
    assert!(link.left > rect.left && link.right < rect.right, "inside the plate");
    let mut placed = BarPlaced { plate: bar, hint: rect, laid, ..BarPlaced::default() };
    placed.controls.push((ALL_KEYS, link));
    let mut state = BarState { placed: Some(placed), ..BarState::default() };
    let on_link = LogicalPoint { x: (link.left + link.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 };
    assert!(state.press(on_link), "the bar keeps the press");
    assert_eq!(state.release(on_link), Some(ALL_KEYS));
    let on_plate = LogicalPoint { x: rect.left + 2.0, y: on_link.y };
    assert!(state.press(on_plate), "the plate is the bar's too");
    assert_eq!(state.release(on_plate), None);
    assert_eq!(span_control(ALL_KEYS), Some(SpanControl::AllKeys));
    assert_eq!(pick_control(ALL_KEYS, true), Some(PickControl::AllKeys));
}

#[test]
fn a_note_has_its_own_plate_under_the_keys_and_the_bar_holds_it() {
    let plate = LogicalRect { left: 400.0, top: 16.0, right: 880.0, bottom: 60.0 };
    let hint = LogicalRect { left: 420.0, top: 66.0, right: 860.0, bottom: 90.0 };
    let mut placed = BarPlaced { plate, hint, ..BarPlaced::default() };
    place_note(&|text, _| text.len() as f32 * 10.0, &mut placed, "Too small");
    let note = placed.note.expect("placed");
    assert_eq!((note.left, note.top, note.right, note.bottom), (587.0, 96.0, 693.0, 120.0), "centred, 6 DIP under the keys");
    assert!(placed.bounds().bottom > note.bottom, "the bar's layer holds it");
}
