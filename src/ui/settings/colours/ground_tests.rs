//! The two grounds on the colours' view: the mode comes first and is one
//! write, a surface family writes only its ground's key and previews that
//! ground through a fresh model, the seed rows follow the ground previewed,
//! and a light seed drafts and writes the light key.

use super::{Seed, SeedDraft};
use crate::config::{BarStyle, ColourMode, Edit, LightFamilyToken, LightSurfaceSetting};
use crate::locale::Catalog;
use crate::render::LogicalRect;
use crate::render::theme::Ground;
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use std::time::Instant;

#[test]
fn the_mode_row_comes_first_and_the_seed_rows_follow_the_ground_previewed() {
    use crate::ui::settings::row_rule::row_shown;
    assert_eq!(page_rows(Page::Colours)[0].id, RowId::Mode);
    let mut settings = model();
    let shown = |settings: &crate::ui::settings::model::SettingsModel, seed| {
        row_shown(settings, Page::Colours, 0, RowId::Seed(seed))
    };
    assert!(shown(&settings, Seed::Accent) && shown(&settings, Seed::Surfaces) && shown(&settings, Seed::Text));
    assert!(!shown(&settings, Seed::LightSurfaces) && !shown(&settings, Seed::LightText));
    settings.colours.previewing = Some(Ground::Light);
    assert!(shown(&settings, Seed::Accent) && shown(&settings, Seed::LightSurfaces) && shown(&settings, Seed::LightText));
    assert!(!shown(&settings, Seed::Surfaces) && !shown(&settings, Seed::Text));
}

#[test]
fn choosing_fog_while_dark_previews_light_writes_only_the_light_surfaces_and_survives_a_new_model() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    let chosen = view.activate(Target::Segment(RowId::Surfaces, 4), Instant::now());
    let fog = LightSurfaceSetting::Family(LightFamilyToken::Fog);
    assert!(matches!(
        chosen.action,
        SettingsAction::Commit { ref edits, .. } if edits == &[Edit::LightSurfaces(fog)]
    ));
    assert_eq!(view.model.colours.previewing, Some(Ground::Light), "the chip shows");
    let mut written = model();
    written.settings.look.light_surfaces = fog;
    view.set_model(written);
    assert_eq!(view.model.colours.previewing, Some(Ground::Light), "a fresh model keeps the preview");
    assert_eq!(super::surfaces_chosen(&view.model), Some(4), "the light family is ringed");
    let again = view.activate(Target::Segment(RowId::Surfaces, 4), Instant::now());
    assert_eq!(again.action, SettingsAction::None, "already chosen");
    let warm = view.activate(Target::Segment(RowId::Surfaces, 0), Instant::now());
    assert_eq!(warm.action, SettingsAction::None, "Warm is already the dark family");
    assert_eq!(view.model.colours.previewing, None, "the live ground again");
}

#[test]
fn the_mode_is_one_write_and_previews_the_ground_it_draws() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    view.model.colours.previewing = Some(Ground::Light);
    let chosen = view.activate(Target::Segment(RowId::Mode, 2), Instant::now());
    assert!(matches!(
        chosen.action,
        SettingsAction::Commit { ref edits, .. } if edits == &[Edit::Mode(ColourMode::System)]
    ));
    assert_eq!(view.model.colours.previewing, None);
    assert_eq!(crate::ui::settings::values::chosen_option(&view.model, RowId::Mode), Some(0));
}

#[test]
fn a_light_seed_drafts_and_writes_the_light_key() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    let track = LogicalRect { left: 100.0, top: 0.0, right: 400.0, bottom: 28.0 };
    view.hits.push((track, Target::SeedTrack(Seed::LightText, 2)));
    view.colours.shown.push((Seed::LightText, crate::render::theme::Rgb8::new(0x1F, 0x1B, 0x16)));
    let at = crate::render::LogicalPoint { x: 100.0, y: 14.0 };
    let pressed = view
        .seed_press(Some(Target::SeedTrack(Seed::LightText, 2)), at)
        .expect("the track answers");
    assert!(matches!(pressed.action, SettingsAction::PreviewSeed(Some(SeedDraft::LightText(_)))));
    let released = view.seed_release().expect("the slider was held");
    assert!(matches!(
        released.action,
        SettingsAction::Commit { ref edits, .. } if matches!(edits.as_slice(), [Edit::LightText(_)])
    ));
}
