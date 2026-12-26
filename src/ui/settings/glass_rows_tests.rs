//! Glass in Settings: the two style rows and what `config.ini` leaves of them,
//! the card that shows under glass, the materials, the lens's colour, the
//! accent's rule on each glass, and why glass is solid.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::colours::{Seed, lens_swatch_chosen, material_chosen};
use super::content::row_text;
use super::copy;
use super::geometry::SETTINGS_SIZE;
use super::glass_harness::{LENS, config, drawn, view};
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::{group_condition, reason, revealer, row_shown};
use super::rows::{RowId, spec_of};
use super::target::Target;
use super::test_model::model_with;
use super::values::{chosen_option, option_edits};
use super::SettingsView;
use crate::config::{BarStyle, ConfigFile, Edit, HexColour, LookStyle, MaterialToken, SettingKey, store_from_text};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{GlassSignal, LogicalPoint, RenderDevice, SolidReason};

const EVERY_REASON: [SolidReason; 9] = [
    SolidReason::ContrastTheme,
    SolidReason::TransparencyOff,
    SolidReason::EnergySaver,
    SolidReason::RemoteSession,
    SolidReason::SoftwareRenderer,
    SolidReason::EffectsUnsupported,
    SolidReason::EffectsSlow,
    SolidReason::Unread(GlassSignal::Transparency),
    SolidReason::Failed,
];

fn committed(action: SettingsAction) -> (Vec<Edit>, String) {
    match action {
        SettingsAction::Commit { edits, label, .. } => (edits, label.render(Catalog::english())),
        other => panic!("{other:?}"),
    }
}

#[test]
fn glass_chosen_in_either_style_row_is_for_both_and_another_style_in_either_takes_it_off() {
    let plain = view("[look]\nstart_style = console\n").model;
    assert_eq!((chosen_option(&plain, RowId::BarStyle), chosen_option(&plain, RowId::StartStyle)), (Some(0), Some(1)));
    for row in [RowId::BarStyle, RowId::StartStyle] {
        let (edits, label) = option_edits(&plain, row, 2).expect("glass");
        assert_eq!((edits, label.render(Catalog::english()).as_str()), (vec![Edit::Style(LookStyle::Glass)], "Style to Glass"));
    }
    let glass = view("[look]\nstyle = glass\nstart_style = console\n").model;
    for row in [RowId::BarStyle, RowId::StartStyle] {
        assert_eq!(chosen_option(&glass, row), Some(2));
        assert_eq!(option_edits(&glass, row, 2), None, "chosen already");
        let said = reason(&glass, Page::Appearance, 0, row).expect("it says how far glass goes");
        assert_eq!((said.text, said.holds), (copy::GLASS_COVERS_BOTH, false));
    }
    let off = Edit::Unset(SettingKey::Style);
    let edits = |row, index| option_edits(&glass, row, index).expect("another style").0;
    assert_eq!(edits(RowId::BarStyle, 0), vec![off.clone()], "the bar was premium: only the glass goes");
    assert_eq!(edits(RowId::BarStyle, 1), [off.clone(), Edit::BarStyle(BarStyle::Console)], "one step for both keys");
    assert_eq!(edits(RowId::StartStyle, 0), [off.clone(), Edit::StartStyle(BarStyle::Premium)]);
    assert_eq!(edits(RowId::StartStyle, 1), [off]);
}

#[test]
fn a_style_row_offers_what_config_ini_leaves_and_names_its_line() {
    let english = Catalog::english();
    let row = |model: &super::SettingsModel, id| {
        let spec = spec_of(id).expect("a row");
        let names = super::copy::STYLE_CHOICES.iter().enumerate().filter(|(index, _)| super::style_rows::is_offered(model, id, *index));
        let names: Vec<_> = names.map(|(_, name)| english.text(*name)).collect();
        (row_text(model, spec, None, (false, Page::Appearance, 0), english), names)
    };
    let on = model_with(&config("[look]\nstyle = glass\n"));
    let off = model_with(&config("[look]\nstyle = standard\n"));
    let bar = model_with(&config("[look]\nbar_style = console\n"));
    let both = model_with(&config("[look]\nstyle = standard\nbar_style = console\n"));
    for id in [RowId::BarStyle, RowId::StartStyle] {
        let (text, names) = row(&on, id);
        assert!(text.locked() && text.help.contains("style = glass") && names.len() == 3, "{}", text.help);
        let (text, names) = row(&off, id);
        assert!(!text.locked() && text.help.contains("style = standard"), "{}", text.help);
        assert_eq!(names, ["Premium", "Console"], "glass cannot be had");
    }
    let (text, names) = row(&bar, RowId::BarStyle);
    assert!(!text.locked() && text.help.contains("bar_style = console"), "{}", text.help);
    assert_eq!(names, ["Console", "Glass"]);
    assert_eq!(chosen_option(&bar, RowId::BarStyle), Some(1));
    assert_eq!(option_edits(&bar, RowId::BarStyle, 0), None, "config.ini keeps the style");
    assert_eq!(option_edits(&bar, RowId::BarStyle, 2).expect("glass").0, [Edit::Style(LookStyle::Glass)]);
    assert_eq!(row(&bar, RowId::StartStyle).1.len(), 3, "the other row is as it was");
    assert!(row(&both, RowId::BarStyle).0.locked() && !row(&both, RowId::StartStyle).0.locked());
}

#[test]
fn resetting_a_style_row_or_the_page_takes_glass_off() {
    let mut glass = view("[look]\nstyle = glass\n");
    glass.model.away_from_default = vec![SettingKey::Style];
    let text = row_text(&glass.model, spec_of(RowId::BarStyle).expect("a row"), None, (false, Page::Appearance, 0), Catalog::english());
    assert!(text.resettable);
    let reset = glass.activate(Target::Reset(RowId::BarStyle), Instant::now()).action;
    assert!(matches!(reset, SettingsAction::Reset { key: SettingKey::Style, .. }), "{reset:?}");
    let chosen = "[look]\nstyle = glass\nmaterial = lens\nlens_colour = #1546FF\n";
    let preset = format!("[look]\npreset = preset.0a1b2c3d\n[preset.0a1b2c3d]\nname = Cobalt\n{}", &chosen["[look]\n".len()..]);
    for text in [chosen, &preset] {
        let store = store_from_text(text);
        let operations: Vec<_> = Page::Appearance.keys().into_iter().flat_map(crate::config::reset_operations).collect();
        let after = store.with_operations(&operations).expect("applies").0;
        let look = crate::config::resolve(after.look(), &ConfigFile::default(), &[], crate::config::ThemeRules::UNCHECKED).settings.look;
        assert_eq!(look.glass, crate::config::EffectiveGlass::DEFAULT, "{text}");
    }
}

#[test]
fn the_glass_card_shows_under_glass_and_search_finds_it_through_the_bar_s_style() {
    let (plain, smoked, lens) = (view("").model, view("[look]\nstyle = glass\n").model, view("[look]\nstyle = glass\nmaterial = lens\n").model);
    for id in [RowId::Material, LENS] {
        assert!(!row_shown(&plain, Page::Appearance, 0, id) && row_shown(&smoked, Page::Appearance, 0, id));
        let by = revealer(&plain, 0, id).expect("hidden");
        assert_eq!(by.row, RowId::BarStyle);
        assert_eq!(by.condition.map(|words| words.render(Catalog::english())).as_deref(), Some("Shows when Bar style is Glass"));
    }
    let says = |model, id| reason(model, Page::Appearance, 0, id).map(|reason| (reason.text, reason.holds));
    assert_eq!(says(&smoked, LENS), Some((copy::ONLY_THE_LENS, true)));
    assert_eq!(says(&lens, LENS), None);
    for id in [RowId::Surfaces, RowId::Seed(Seed::Surfaces), RowId::Seed(Seed::LightText)] {
        assert_eq!((says(&plain, id), says(&smoked, id)), (None, Some((copy::GLASS_OWN_SURFACES, true))), "{id:?}");
    }
    for id in [RowId::Accent, RowId::CustomAccent, RowId::Seed(Seed::Accent)] {
        assert_eq!((says(&smoked, id), says(&lens, id)), (None, Some((copy::GLASS_LENS_ACCENT, false))), "{id:?}");
    }
}

#[test]
fn every_reason_glass_is_solid_is_said_atop_the_card_and_blocks_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut said = Vec::new();
    for solid in EVERY_REASON {
        let mut view = view("[look]\nstyle = glass\nmaterial = lens\n");
        view.model.glass_solid = Some(solid);
        let condition = group_condition(&view.model, Page::Appearance, RowId::Material).expect("it is said");
        assert!(!condition.holds && !said.contains(&condition.text), "{solid:?} has words of its own");
        said.push(condition.text);
        view.pending_row = Some(RowId::Material);
        drawn(&device, &mut view, (SETTINGS_SIZE, 100), &Palette::CORRIDOR);
        for target in [Target::Segment(RowId::Material, 0), Target::Segment(LENS, 3), Target::SeedTrack(Seed::Lens, 0)] {
            assert!(view.hits.iter().any(|(_, hit)| *hit == target), "{solid:?} {target:?}");
        }
    }
    assert_eq!(group_condition(&view("[look]\nstyle = glass\n").model, Page::Appearance, RowId::Material), None, "glass shows");
}

#[test]
fn a_material_is_chosen_by_its_picture_and_the_arrows_unless_config_ini_holds_it() {
    let now = Instant::now();
    let mut glass = view("[look]\nstyle = glass\n");
    assert_eq!(material_chosen(&glass.model), Some(1), "smoked is the default");
    assert_eq!(glass.activate(Target::Segment(RowId::Material, 1), now).action, SettingsAction::None);
    let (edits, label) = committed(glass.activate(Target::Segment(RowId::Material, 2), now).action);
    assert_eq!((edits, label.as_str()), (vec![Edit::Material(MaterialToken::Lens)], "Material to Lens"));
    let mut locked = SettingsView::new(model_with(&config("[look]\nstyle = glass\nmaterial = frosted\n")), BarStyle::Premium, Catalog::english());
    assert_eq!(locked.activate(Target::Segment(RowId::Material, 2), now).action, SettingsAction::None);
}

#[test]
fn the_lens_s_colour_comes_from_a_swatch_the_field_or_a_slider_and_is_kept_as_picked() {
    let now = Instant::now();
    let mut lens = view("[look]\nstyle = glass\nmaterial = lens\n");
    assert_eq!(lens_swatch_chosen(&lens.model), Some(0));
    let green = HexColour { red: 0x3F, green: 0xA6, blue: 0x6B };
    let (edits, label) = committed(lens.activate(Target::Segment(LENS, 2), now).action);
    assert_eq!((edits, label.as_str()), (vec![Edit::LensColour(green)], "Lens colour to #3FA66B"));
    // A grey no text reads on: written as typed, drawn moved, and said.
    let typed = lens.apply_colours_field(LENS, "#7C7F86").flatten().expect("a change").action;
    let grey = HexColour { red: 0x7C, green: 0x7F, blue: 0x86 };
    assert_eq!(committed(typed).0, [Edit::LensColour(grey)]);
    assert!(lens.apply_colours_field(LENS, "#f28c28").flatten().is_none(), "the colour it has");
    let device = RenderDevice::new().expect("a render device");
    lens.pending_row = Some(LENS);
    drawn(&device, &mut lens, (SETTINGS_SIZE, 100), &Palette::CORRIDOR);
    let track = lens.hits.iter().find(|(_, target)| *target == Target::SeedTrack(Seed::Lens, 0)).expect("a track").0;
    let at = LogicalPoint { x: (track.left + track.right) / 2.0, y: track.top + 14.0 };
    let held = lens.seed_press(Some(Target::SeedTrack(Seed::Lens, 0)), at).expect("held").action;
    assert!(matches!(held, SettingsAction::PreviewSeed(Some(super::SeedDraft::Lens(_)))), "{held:?}");
    let (edits, _) = committed(lens.seed_release().expect("let go").action);
    assert!(matches!(edits[..], [Edit::LensColour(_)]), "written once, at the end: {edits:?}");
}

/// The held channel, then another one, then the glass: only what a track was
/// measured for gives it its kept spans.
#[test]
fn a_track_s_kept_spans_follow_the_other_channels_and_the_glass() {
    let mut smoked = view("[look]\nstyle = glass\nmaterial = smoked\n");
    let channels = Seed::Accent.channels();
    let hue = |view: &mut SettingsView, red| {
        let values = crate::ui::controls::channel_values(crate::render::theme::Rgb8::new(red, 0x3B, 0x30), &channels);
        let kept = view.refused_on((Seed::Accent, &Palette::CORRIDOR), values, 0);
        (kept, super::colours::refused_spans((Seed::Accent, &view.model.colours, &Palette::CORRIDOR), values, 0))
    };
    for red in [0xE0, 0xE0, 0x60, 0x30] {
        let (kept, measured) = hue(&mut smoked, red);
        assert_eq!(kept, measured, "{red:#x}");
    }
    let (on_dark, _) = hue(&mut smoked, 0xE0);
    assert!(!on_dark.is_empty(), "the alert's hue is out of reach");
    smoked.model.colours.glass = view("[look]\nstyle = glass\nmaterial = lens\n").model.colours.glass;
    assert!(hue(&mut smoked, 0xE0).0.is_empty(), "the lens refuses none");
}

#[test]
fn a_typed_accent_is_judged_by_the_glass_it_is_drawn_on() {
    let typed = |look: &str, accent: &str| {
        let mut view = view(look);
        let outcome = view.apply_field(RowId::CustomAccent, accent).expect("an answer");
        let refused = view.note.is_some();
        assert_eq!(matches!(outcome.action, SettingsAction::Commit { .. }), !refused);
        (refused, view)
    };
    let (faint, alert) = ("#303030", "#E0533B");
    assert!(typed("", faint).0 && typed("", alert).0, "refused on the surfaces");
    let lens = "[look]\nstyle = glass\nmaterial = lens\n";
    assert!(!typed(lens, faint).0 && !typed(lens, alert).0, "the lens shows it in the logo alone");
    for material in ["frosted", "smoked"] {
        let look = format!("[look]\nstyle = glass\nmaterial = {material}\n");
        assert!(!typed(&look, faint).0, "{material} moves a faint one until it reads");
        let (refused, view) = typed(&look, alert);
        assert!(refused, "{material}: an accent may never pass for the alert");
        let remedy = view.colours.remedy.as_ref().expect("a way out");
        for colour in &remedy.colours {
            assert!(view.model.colours.accent_verdict(&Palette::CORRIDOR, *colour).is_ok(), "{material}: {colour:?}");
        }
    }
}
