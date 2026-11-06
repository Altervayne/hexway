//! Hexsnap's hint lists, stage by stage, as the tables give them: each lists
//! what that stage answers, Esc first as in every tool's list, Page Up and
//! Page Down share one item, the Ctrl item says snapping is off while held,
//! and it is never dropped while a drag is drawing.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::screen_tools::SnapStage;
use crate::ui::instruments::hint_items::{HintFor, hint_items};

fn labels(stage: SnapStage, control: bool) -> Vec<String> {
    hint_items(HintFor::Snap { stage, control }, Catalog::english()).iter().map(|item| item.label.to_owned()).collect()
}

#[test]
fn each_stage_lists_its_own_keys_in_its_order_with_esc_first() {
    let cases: [(SnapStage, &[&str]); 10] = [
        (SnapStage::AimWindow, &["Cancel", "Take this window", "Smaller or larger", "Draw an area", "Hold to skip snap"]),
        (SnapStage::AimElement, &["Cancel", "Take this control", "Smaller or larger", "Change level", "Draw an area"]),
        (SnapStage::AimQuiet, &["Cancel", "Take this window", "Draw an area", "Hold to skip snap"]),
        (SnapStage::Drawing, &["Cancel", "Hold to skip snap", "Hold to move the area"]),
        (SnapStage::Anchored, &["Cancel", "Move 1 px", "Move 10 px", "Capture"]),
        (SnapStage::WindowMode, &["Cancel", "Capture this window", "Next mode"]),
        (SnapStage::ScreenMode, &["Cancel", "Capture this screen"]),
        (SnapStage::AllScreensMode, &["Cancel", "Capture all screens"]),
        (SnapStage::TextMode, &["Cancel", "Select the text to copy"]),
        (SnapStage::Held, &["Cancel", "Move 1 px", "Move 10 px", "Record"]),
    ];
    for (stage, wanted) in cases {
        assert_eq!(labels(stage, false), wanted, "{stage:?}");
    }
}

#[test]
fn page_up_and_page_down_share_one_item_and_ctrl_held_says_snapping_is_off() {
    let items = hint_items(HintFor::Snap { stage: SnapStage::AimElement, control: false }, Catalog::english());
    let level = items.iter().find(|item| item.label == "Change level").expect("listed");
    let chips: Vec<&str> = level.parts.iter().map(|part| part.text.as_str()).collect();
    assert_eq!(chips, ["Page Up", "Page Down"]);
    assert_eq!(labels(SnapStage::Drawing, true)[1], "Snapping is off while held");
    let french = hint_items(HintFor::Snap { stage: SnapStage::AimWindow, control: false }, Catalog::bundled("fr").expect("bundled"));
    assert_eq!(french.first().map(|item| item.label), Some("Annuler"));
}

#[test]
fn the_ctrl_item_is_never_dropped_while_drawing_and_goes_first_while_aiming() {
    let ctrl = |stage| {
        let items = hint_items(HintFor::Snap { stage, control: false }, Catalog::english());
        items.into_iter().find(|item| item.label == "Hold to skip snap").map(|item| item.priority)
    };
    assert_eq!(ctrl(SnapStage::Drawing), Some(0), "kept while a drag draws");
    assert!(ctrl(SnapStage::AimWindow).is_some_and(|priority| priority > 0), "droppable while aiming");
}
