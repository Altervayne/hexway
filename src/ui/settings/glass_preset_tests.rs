//! The style rows beside a preset and beside `config.ini`: leaving glass
//! leaves no trace a later preset stumbles on, no row offers a reset that
//! changes nothing, and the arrows start at the first of a row with none
//! chosen.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::content::row_text;
use super::geometry::SETTINGS_SIZE;
use super::glass_harness::{LENS, config, drawn, view};
use super::outcome::SettingsAction;
use super::pages::Page;
use super::rows::{RowId, spec_of};
use super::style_rows::preset_edits;
use super::target::Target;
use super::test_model::model_with;
use super::values::option_edits;
use super::{SettingsModel, SettingsView};
use crate::config::{Edit, HexColour, SettingKey, store_from_text};
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// Two presets of glass and one that says nothing of it.
const PRESETS: &str = "[preset.0a1b2c3d]\nname = Cobalt\nstyle = glass\n[preset.1a1b2c3d]\nname = Haze\nstyle = glass\n\
                       [preset.2a1b2c3d]\nname = Plain\nform = islands\n";

/// The settings file `text` after `edits`.
fn after(text: &str, edits: &[Edit]) -> String {
    let operations: Vec<_> = edits.iter().flat_map(Edit::operations).collect();
    let mut lines = store_from_text(text).with_operations(&operations).expect("applies").0.line_texts().join("\n");
    lines.push('\n');
    lines
}

fn styled(text: &str, index: usize) -> String {
    after(text, &option_edits(&view(text).model, RowId::BarStyle, index).expect("a change").0)
}

fn chosen(text: &str, preset: usize) -> String {
    let model = view(text).model;
    after(text, &preset_edits(&model, &model.user_presets[preset]))
}

fn is_glass(text: &str) -> bool {
    view(text).model.settings.look.glass.is_on()
}

fn resettable(model: &SettingsModel, id: RowId) -> bool {
    row_text(model, spec_of(id).expect("a row"), None, (false, Page::Appearance, 0), Catalog::english()).resettable
}

#[test]
fn glass_turned_on_and_off_leaves_no_key_and_a_preset_of_glass_shows_after_it() {
    let start = format!("[look]\nform = islands\n{PRESETS}");
    let off = styled(&styled(&start, 2), 0);
    assert!(!is_glass(&off) && !off.contains("style = standard"), "{off}");
    assert!(is_glass(&chosen(&off, 0)));
    // Over a preset that asks for it, only the standard style keeps glass off.
    let kept_off = styled(&chosen(&start, 0), 0);
    assert!(!is_glass(&kept_off) && kept_off.contains("style = standard"), "{kept_off}");
    assert!(is_glass(&chosen(&kept_off, 1)), "the next preset asks for glass");
    assert!(!is_glass(&chosen(&kept_off, 2)), "and one that does not brings none");
    assert!(is_glass(&styled(&kept_off, 2)));
}

#[test]
fn a_style_row_offers_no_reset_that_changes_nothing() {
    let away = |mut model: SettingsModel| {
        model.away_from_default = SettingKey::ALL.to_vec();
        model
    };
    let glass = away(view("[look]\nstyle = glass\n").model);
    let mut preset = view(&format!("[look]\npreset = preset.0a1b2c3d\n{PRESETS}"));
    preset.model = away(preset.model);
    assert!(preset.model.settings.look.glass.is_on());
    for (id, other, key) in [(RowId::BarStyle, RowId::StartStyle, "bar_style"), (RowId::StartStyle, RowId::BarStyle, "start_style")] {
        assert!(resettable(&glass, id));
        assert!(!resettable(&preset.model, id), "the preset's glass would stay");
        assert_eq!(preset.activate(Target::Reset(id), Instant::now()).action, SettingsAction::None);
        let held = away(model_with(&config(&format!("[look]\n{key} = console\n"))));
        assert!(!resettable(&held, id) && resettable(&held, other), "config.ini holds {key}");
    }
}

#[test]
fn the_arrows_start_at_the_first_of_a_row_with_none_chosen() {
    let mut lens = view("[look]\nstyle = glass\nmaterial = lens\nlens_colour = #123456\n");
    lens.pending_row = Some(LENS);
    let device = RenderDevice::new().expect("a render device");
    drawn(&device, &mut lens, (SETTINGS_SIZE, 100), &Palette::CORRIDOR);
    let press = |view: &mut SettingsView, key| {
        view.focus = Some(Target::Segment(LENS, 0));
        view.on_key(StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false }, Instant::now()).action
    };
    assert_eq!(press(&mut lens, StartKey::Left), SettingsAction::None);
    let SettingsAction::Commit { edits, .. } = press(&mut lens, StartKey::Right) else {
        panic!("the first swatch is taken");
    };
    assert_eq!(edits, [Edit::LensColour(HexColour { red: 0xF2, green: 0x8C, blue: 0x28 })]);
}
