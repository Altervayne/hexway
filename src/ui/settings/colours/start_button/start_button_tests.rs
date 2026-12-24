//! The Start button's page: Appearance leads to it and it leads back, a
//! glyph or letters become the button's icon in one step, refused letters
//! write nothing, the accent line waits under the logo, each row says what
//! its state calls for, the fill shows only with a picture and the position
//! only while it fills, and a crop drag writes once when let go and nothing
//! when the press is lost.

use crate::config::{BarStyle, Edit, StartButtonMode, StartButtonSearch, TileIcon};
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::settings::SettingsView;
use crate::ui::settings::colours::with_model_rows;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::{reason, revealer, row_shown};
use crate::ui::settings::rows::{RowId, page_rows, spec_of};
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
    view.activate(Target::Button(RowId::StartButtonPage), std::time::Instant::now());
    assert_eq!(view.page, Page::StartButton);
    assert_eq!(Page::StartButton.parent(), Some(Page::Appearance));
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
fn the_accent_line_waits_under_the_logo_and_each_row_says_what_its_state_calls_for() {
    let english = Catalog::english();
    let mut model = model();
    let waits = reason(&model, Page::StartButton, 0, RowId::StartButtonUnderline).expect("the logo has its own line");
    assert_eq!((waits.text, waits.holds), (crate::ui::settings::copy::START_BUTTON_UNDERLINE_LOGO, true));
    let help = |model: &crate::ui::settings::SettingsModel, id| {
        let spec = spec_of(id).expect("a row");
        crate::ui::settings::content::row_text(model, spec, None, (false, Page::StartButton, 0), english).help
    };
    assert_eq!(help(&model, RowId::StartButtonUnderline), "The Hexway logo has its own line.");
    assert_eq!(help(&model, RowId::StartButton), "The same on every bar.");
    model.settings.look.start_button.mode = StartButtonMode::Icon;
    assert_eq!(reason(&model, Page::StartButton, 0, RowId::StartButtonUnderline), None, "an icon's line is the person's");
    assert_eq!(help(&model, RowId::StartButton), "Pick a glyph, letters or a picture below; until then, the logo shows.");
    model.settings.look.start_button.icon = Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()));
    assert_eq!(help(&model, RowId::StartButtonPicture), "Your picture; choose another, or reset to go back to the logo.");
    let room = english.text(crate::ui::settings::copy::START_SEARCH_FIELD.help.expect("a help")).to_owned();
    assert_eq!(help(&model, RowId::StartButtonSearch), room, "no main bar known");
    let docked = crate::ui::bar::layout_tests::spec(
        crate::config::DockEdge::Bottom,
        crate::config::BarForm::Docked,
        BarStyle::Premium,
        48.0,
        crate::config::BarWidth::Slim,
    );
    let slice = |search| crate::ui::StartSlice::laid_out(crate::ui::bar::BarSpec { start_search: search, ..docked }, 1920.0);
    let mut view = SettingsView::new(model.clone(), BarStyle::Premium, english);
    assert!(view.set_start_slice(slice(StartButtonSearch::WhenRoom)), "a new slice");
    assert!(!view.set_start_slice(slice(StartButtonSearch::WhenRoom)), "the same slice changes nothing");
    assert_eq!(help(&view.model, RowId::StartButtonSearch), room, "the field shows");
    view.set_start_slice(slice(StartButtonSearch::Off));
    assert_eq!(help(&view.model, RowId::StartButtonSearch), "No room on your main bar, so it shows the plain button.");
}

#[test]
fn the_fill_shows_only_with_a_picture_the_position_only_while_it_fills_and_a_drag_writes_once() {
    let mut model = model();
    let shown = |model: &crate::ui::settings::SettingsModel, id: RowId| {
        let listed = with_model_rows(Page::StartButton, model, page_rows(Page::StartButton).to_vec())
            .iter()
            .any(|spec| spec.id == id);
        assert_eq!(listed, row_shown(model, Page::StartButton, 0, id), "{id:?}: listed as revealed");
        listed
    };
    assert!(!shown(&model, RowId::StartButtonFill) && !shown(&model, RowId::StartButtonCrop));
    model.settings.look.start_button.icon = Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()));
    assert!(shown(&model, RowId::StartButtonFill) && !shown(&model, RowId::StartButtonCrop));
    assert_eq!(revealer(&model, 0, RowId::StartButtonCrop).map(|by| by.row), Some(RowId::StartButtonFill));
    let fill = spec_of(RowId::StartButtonFill).expect("a row");
    assert!(!crate::ui::settings::content::may_reset(fill), "its reset would bring the logo back");
    model.settings.look.start_button.mode = StartButtonMode::Fill;
    assert!(shown(&model, RowId::StartButtonCrop));
    model.settings.look.start_button.icon = Some(TileIcon::Glyph("star".to_owned()));
    assert!(!shown(&model, RowId::StartButtonFill), "a fill with a glyph hides its row");
    assert_eq!(revealer(&model, 0, RowId::StartButtonCrop).map(|by| by.row), Some(RowId::StartButtonPicture));
    model.settings.look.start_button.icon = Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()));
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

#[test]
fn the_preview_stands_on_the_bar_s_colours_and_not_the_window_s() {
    use crate::render::theme::Palette;
    use crate::render::{LogicalRect, RenderDevice};
    let docked = crate::ui::bar::layout_tests::spec(
        crate::config::DockEdge::Bottom,
        crate::config::BarForm::Docked,
        BarStyle::Premium,
        48.0,
        crate::config::BarWidth::Slim,
    );
    let device = RenderDevice::new().expect("a render device");
    let drawn = |bar: Palette| {
        let mut model = model();
        model.colours.bar = bar;
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        view.set_start_slice(crate::ui::StartSlice::laid_out(docked, 1920.0));
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: 700.0, bottom: 60.0 };
        let pixels = device.draw_pixels_sized(700, 60, |context| view.draw_bar_preview(context, &Palette::CORRIDOR, bounds));
        let at = (4 * 700 + 60) * 4;
        pixels.expect("a drawn preview").bytes()[at]
    };
    assert!(drawn(Palette::CORRIDOR_LIGHT) > 200 && drawn(Palette::CORRIDOR) < 60);
}
