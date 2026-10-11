//! The Start button's page: Appearance leads to it and it leads back, a
//! glyph or letters become the button's icon in one step, refused letters
//! write nothing, the position row shows only with a picture, and a crop
//! drag writes once when let go and nothing when the press is lost.

use crate::config::{BarStyle, Edit, StartButtonMode, TileIcon};
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::settings::SettingsView;
use crate::ui::settings::colours::with_model_rows;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::start::CropDrag;

fn view() -> SettingsView {
    SettingsView::new(model(), BarStyle::Premium, Catalog::english())
}

fn edits_of(action: SettingsAction) -> Vec<Edit> {
    match action {
        SettingsAction::Commit { edits, .. } => edits,
        other => panic!("one write: {other:?}"),
    }
}

#[test]
fn the_page_opens_from_appearance_and_a_glyph_or_letters_become_the_icon() {
    let mut view = view();
    let opened = view.start_button_activate(Target::Button(RowId::StartButtonPage));
    assert!(opened.is_some());
    assert_eq!(view.page, Page::StartButton);
    assert!(!view.rail_pages().contains(&Page::StartButton));
    let glyph = view
        .start_button_activate(Target::Line(RowId::StartButtonGlyphs, 5))
        .expect("a glyph");
    let edits = edits_of(glyph.action);
    assert!(matches!(edits.as_slice(), [Edit::StartButtonIcon(TileIcon::Glyph(_)), Edit::StartButton(StartButtonMode::Icon)]));
    let letters = view.apply_letters("hx").expect("a write");
    assert!(matches!(
        edits_of(letters.action).as_slice(),
        [Edit::StartButtonIcon(TileIcon::Letters(letters)), _] if letters == "hx"
    ));
    let refused = view.apply_letters("Hex").expect("a refusal");
    assert!(!matches!(refused.action, SettingsAction::Commit { .. }));
    assert_eq!(view.note.as_ref().map(|(row, _)| *row), Some(RowId::StartButtonLetters));
}

#[test]
fn the_position_shows_only_with_a_picture_and_a_drag_writes_once() {
    let mut model = model();
    let rows = |model: &crate::ui::settings::SettingsModel| {
        with_model_rows(Page::StartButton, model, page_rows(Page::StartButton).to_vec())
    };
    assert!(rows(&model).iter().all(|spec| spec.id != RowId::StartButtonCrop));
    model.settings.look.start_button.icon = Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()));
    assert!(rows(&model).iter().any(|spec| spec.id == RowId::StartButtonCrop));
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    let fit = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 200.0,
        bottom: 100.0,
    };
    view.colours.start_button.stage_fit = Some(fit);
    let at = |x: f32| LogicalPoint { x, y: 50.0 };
    let stage = Some(Target::Line(RowId::StartButtonCrop, 1));
    view.crop_press(stage, at(100.0)).expect("the stage answers");
    let moved = view.crop_follow(at(140.0)).expect("held");
    assert!(moved.redraw);
    assert!(matches!(view.colours.start_button.drag, Some(CropDrag::Focus { .. })));
    let released = view.crop_release().expect("let go");
    assert!(matches!(edits_of(released.action).as_slice(), [Edit::StartButtonFocus((70, 50)), Edit::StartButtonZoom(100)]));
    assert_eq!(view.crop_release(), None);
    view.crop_press(stage, at(100.0));
    view.crop_follow(at(10.0));
    let lost = view.crop_cancel().expect("held");
    assert!(!matches!(lost.action, SettingsAction::Commit { .. }));
    assert_eq!(view.colours.start_button.draft, None);
}
