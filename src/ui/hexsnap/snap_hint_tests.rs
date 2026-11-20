//! Hexsnap's hint lists, stage by stage, as the tables give them: each lists
//! what that stage answers, Esc first as in every tool's list. While Region
//! aims, Larger and Smaller follow Esc wherever there is a level to step to,
//! each the wheel turned its way or a Page key; a narrow list drops Ctrl
//! first, then Smaller, then Larger, and never Esc, Select or Draw. The
//! Ctrl item says snapping is off while held, and is never dropped while a
//! drag is drawing.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::screen_tools::SnapStage;
use crate::ui::controls::Join;
use crate::ui::instruments::hint_items::{HintFor, hint_items};

fn labels(stage: SnapStage, control: bool) -> Vec<String> {
    hint_items(HintFor::Snap { stage, snapping: true, control }, Catalog::english()).iter().map(|item| item.label.to_owned()).collect()
}

/// The Ctrl item's words while drawing, for the remembered mode and Ctrl.
fn ctrl_words(snapping: bool, control: bool) -> String {
    let items = hint_items(HintFor::Snap { stage: SnapStage::Drawing, snapping, control }, Catalog::english());
    items.into_iter().find(|item| item.parts.iter().any(|part| part.text == "Ctrl")).map(|item| item.label.to_owned()).unwrap_or_default()
}

#[test]
fn hexsnap_s_ctrl_item_reads_from_the_remembered_mode_and_whether_ctrl_is_down() {
    assert_eq!(ctrl_words(true, false), "Hold to skip snap");
    assert_eq!(ctrl_words(true, true), "Snapping is off while held");
    assert_eq!(ctrl_words(false, false), "Hold to snap");
    assert_eq!(ctrl_words(false, true), "Snapping is on while held");
}

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

#[test]
fn each_stage_lists_its_own_keys_in_its_order_with_esc_first() {
    let stepping: &[&str] = &["Cancel", "Larger", "Smaller", "Select", "Draw", "Hold to skip snap"];
    let cases: [(SnapStage, &[&str]); 12] = [
        (SnapStage::AimWindow, stepping),
        (SnapStage::AimElement, stepping),
        (SnapStage::AimQuiet, &["Cancel", "Select", "Draw", "Hold to skip snap"]),
        (SnapStage::Drawing, &["Cancel", "Hold to skip snap", "Hold to move the area", "Loupe"]),
        (SnapStage::Anchored, &["Cancel", "Move 1 px", "Move 10 px", "Select"]),
        (SnapStage::WindowMode, &["Cancel", "Capture this window", "Next mode"]),
        (SnapStage::ScreenMode, &["Cancel", "Capture this screen"]),
        (SnapStage::AllScreensMode, &["Cancel", "Capture all screens"]),
        (SnapStage::TextMode, &["Cancel", "Select the text to copy"]),
        (SnapStage::HeldVideo, &["Cancel", "Hold to skip snap", "Move 1 px", "Move 10 px", "Loupe", "Record"]),
        (SnapStage::HeldPhoto, &["Cancel", "Hold to skip snap", "Move 1 px", "Move 10 px", "Loupe", "Capture"]),
        (SnapStage::HeldText, &["Cancel", "Move 1 px", "Move 10 px", "Loupe", "Read text"]),
    ];
    for (stage, wanted) in cases {
        assert_eq!(labels(stage, false), wanted, "{stage:?}");
    }
}

#[test]
fn larger_and_smaller_are_each_the_wheel_turned_its_way_or_a_page_key_in_both_languages() {
    let chips = |catalog: &'static Catalog| {
        let items = hint_items(HintFor::Snap { stage: SnapStage::AimElement, snapping: true, control: false }, catalog);
        let steps: Vec<(String, Vec<String>, bool, Join)> = items[1..3]
            .iter()
            .map(|item| {
                let parts = item.parts.iter().map(|part| part.text.clone()).collect();
                (item.label.to_owned(), parts, item.parts[0].pointer.is_some(), item.join)
            })
            .collect();
        steps
    };
    let words = |label: &str, wheel: &str, key: &str| (label.to_owned(), vec![wheel.to_owned(), key.to_owned()], true, Join::Either);
    let english = [words("Larger", "Wheel up", "Page Up"), words("Smaller", "Wheel down", "Page Down")];
    assert_eq!(chips(Catalog::english()), english, "the wheel's chip first, then the key, either one");
    let in_french = [words("Plus grand", "Molette haut", "Page Up"), words("Plus petit", "Molette bas", "Page Down")];
    assert_eq!(chips(french()), in_french);
    let french_list = hint_items(HintFor::Snap { stage: SnapStage::AimQuiet, snapping: true, control: false }, french());
    let french_labels: Vec<&str> = french_list.iter().map(|item| item.label).collect();
    assert_eq!(french_labels, ["Annuler", "Choisir", "Dessiner", "Maintenir pour ignorer l'aimantation"]);
    let held = |stage| -> Vec<String> {
        hint_items(HintFor::Snap { stage, snapping: true, control: false }, french()).iter().map(|item| item.label.to_owned()).collect()
    };
    assert_eq!(held(SnapStage::HeldPhoto)[5], "Capturer");
    assert_eq!(held(SnapStage::HeldText)[4], "Lire le texte");
    assert_eq!(held(SnapStage::HeldVideo)[5], "D\u{e9}marrer la vid\u{e9}o");
    assert_eq!(held(SnapStage::HeldPhoto)[1], "Maintenir pour ignorer l'aimantation");
    assert_eq!(held(SnapStage::HeldText)[3], "Loupe");
}

#[test]
fn the_loupe_and_ctrl_are_hinted_on_a_held_area_where_they_apply_and_text_has_no_ctrl() {
    let held = [SnapStage::HeldVideo, SnapStage::HeldPhoto, SnapStage::HeldText];
    for stage in held {
        assert!(labels(stage, false).contains(&"Loupe".to_owned()), "{stage:?}");
        let skips = labels(stage, false).contains(&"Hold to skip snap".to_owned());
        assert_eq!(skips, stage != SnapStage::HeldText, "{stage:?}: Text never snaps, so it never lists Ctrl");
    }
    assert!(labels(SnapStage::HeldPhoto, true).contains(&"Snapping is off while held".to_owned()));
    for stage in [SnapStage::AimWindow, SnapStage::AimQuiet, SnapStage::Anchored, SnapStage::WindowMode] {
        assert!(!labels(stage, false).contains(&"Loupe".to_owned()), "{stage:?}");
    }
    let loupe = |stage| hint_items(HintFor::Snap { stage, snapping: true, control: false }, Catalog::english()).into_iter().find(|item| item.label == "Loupe");
    let drawing = loupe(SnapStage::Drawing).expect("listed while drawing");
    assert_eq!(drawing.parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>(), ["L"]);
    assert!(drawing.priority > 5, "dropped before Ctrl, which a narrow list keeps while drawing");
}

#[test]
fn a_narrow_list_drops_ctrl_then_smaller_then_larger_and_never_esc_capture_or_draw() {
    let items = hint_items(HintFor::Snap { stage: SnapStage::AimElement, snapping: true, control: false }, Catalog::english());
    let priority = |label: &str| items.iter().find(|item| item.label == label).map(|item| item.priority).expect("listed");
    let (ctrl, smaller, larger) = (priority("Hold to skip snap"), priority("Smaller"), priority("Larger"));
    assert!(ctrl > smaller && smaller > larger && larger > 0, "dropped highest first: {ctrl}, {smaller}, {larger}");
    assert_eq!([priority("Cancel"), priority("Select"), priority("Draw")], [0, 0, 0], "never dropped");
}

#[test]
fn ctrl_held_says_snapping_is_off_and_is_never_dropped_while_drawing() {
    assert_eq!(labels(SnapStage::Drawing, true)[1], "Snapping is off while held");
    let ctrl = |stage| {
        let items = hint_items(HintFor::Snap { stage, snapping: true, control: false }, Catalog::english());
        items.into_iter().find(|item| item.label == "Hold to skip snap").map(|item| item.priority)
    };
    assert_eq!(ctrl(SnapStage::Drawing), Some(0), "kept while a drag draws");
    assert!(ctrl(SnapStage::AimWindow).is_some_and(|priority| priority > 0), "droppable while aiming");
}
