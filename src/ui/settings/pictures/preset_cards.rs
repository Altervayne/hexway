//! Appearance's Preset row as cards: the built-in presets, the person's own,
//! then the place that saves the look in use. A card shows what choosing it
//! gives, with what was set by hand and stays; the row's line names those.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::content::{own_screens, user_preset_name};
use super::super::copy::{self, RowCopy};
use super::super::model::SettingsModel;
use super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::rows::RowId;
use super::super::style_rows::preset_edits;
use super::super::values::choice_step;
use super::{Look, Picture};
use crate::config::{BarKey, Edit, EffectiveLook, LookPreset, SettingKey};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::ui::copy::{Phrase, list_text};

/// The look choosing a preset gives, and the palettes it is drawn in on the
/// ground in effect: the bars', and everything else's.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetLook {
    pub look: EffectiveLook,
    pub palette: Palette,
    pub bar: Palette,
}

/// The built-in presets, in the row's order, which its names follow.
const PRESETS: [LookPreset; 6] = LookPreset::ALL;
/// Where the person's own start in the row.
pub(super) const SAVED_FROM: usize = PRESETS.len();

/// Where the place that saves the look is in the row: the last one.
pub(super) fn save_place(model: &SettingsModel) -> usize {
    SAVED_FROM + model.user_presets.len()
}

/// The preset in use, by its place in the row.
pub(in crate::ui::settings) fn chosen_preset(model: &SettingsModel) -> Option<usize> {
    let look = &model.settings.look;
    let saved = look.user_preset.as_ref().and_then(|id| model.user_presets.iter().position(|preset| preset.id == *id));
    saved.map(|at| SAVED_FROM + at).or_else(|| PRESETS.iter().position(|preset| *preset == look.preset.offered()))
}

/// Where the row's one stop rests: the preset in use, or, while `config.ini`
/// chooses it, the place that still answers.
pub(in crate::ui::settings) fn preset_stop(model: &SettingsModel) -> usize {
    if model.settings.is_locked(SettingKey::Preset) { save_place(model) } else { chosen_preset(model).unwrap_or(0) }
}

/// The name under each card.
pub(super) fn preset_names(model: &SettingsModel, catalog: &Catalog) -> Vec<String> {
    let built_in = copy::PRESET_CHOICES.iter().map(|name| catalog.text(*name).to_owned());
    let saved = (0..model.user_presets.len()).map(|at| user_preset_name(model, at, catalog));
    built_in.chain(saved).chain([catalog.text(copy::SAVE_PRESET_BUTTON).to_owned()]).collect()
}

/// The name of the preset in use.
pub(in crate::ui::settings) fn preset_in_use(model: &SettingsModel, catalog: &Catalog) -> String {
    chosen_preset(model).and_then(|at| preset_names(model, catalog).into_iter().nth(at)).unwrap_or_default()
}

/// The card at `index`: the look choosing it gives, its bars and Start placed
/// as in `now`.
pub(super) fn preset_picture(model: &SettingsModel, now: Look, index: usize) -> Picture {
    match model.preset_looks.get(index) {
        _ if index >= save_place(model) => Picture::Save,
        Some(sample) => Picture::Corner(Look::of(&sample.look, (sample.bar, sample.palette), now.placed)),
        None => Picture::Corner(now),
    }
}

/// The edits choosing the person's preset at `at` makes, and their words.
pub(in crate::ui::settings) fn saved_preset_edits(model: &SettingsModel, at: usize, catalog: &Catalog) -> Option<(Vec<Edit>, Phrase)> {
    let label = choice_step(copy::PRESET_STEP).with("choice", user_preset_name(model, at, catalog));
    Some((preset_edits(model, model.user_presets.get(at)?), label))
}

/// The row's line while something a preset sets was set by hand: what stays,
/// a form that screens keep of their own among it.
pub(in crate::ui::settings) fn kept_by_hand(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    if id != RowId::Preset {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for key in &model.set_by_hand {
        let name = hand_set_name(*key).map(|name| catalog.text(name).to_owned());
        names.extend(name.filter(|name| !names.contains(name)));
    }
    let screens = BarKey::inheriting(SettingKey::Form).map(|key| own_screens(model, key, catalog)).unwrap_or_default();
    if !screens.is_empty() {
        names.push(catalog.fill(copy::PRESET_FORM_ON, [&list_text(&screens, catalog)]));
    }
    (!names.is_empty()).then(|| catalog.fill(copy::PRESET_KEEPS, [&list_text(&names, catalog)]))
}

/// What a key a preset sets is called: its row's label.
fn hand_set_name(key: SettingKey) -> Option<TextKey> {
    let label = |row: RowCopy| row.label;
    match key {
        SettingKey::Form => label(copy::FORM),
        SettingKey::Style | SettingKey::BarStyle => label(copy::BAR_STYLE),
        SettingKey::StartStyle => label(copy::START_STYLE),
        SettingKey::Material => label(copy::MATERIAL),
        SettingKey::LensColour => label(copy::LENS_COLOUR),
        SettingKey::Details => Some(copy::DETAILS_NAME),
        SettingKey::Accent => label(copy::ACCENT),
        SettingKey::Surfaces | SettingKey::LightSurfaces => label(copy::SURFACES),
        SettingKey::Text | SettingKey::LightText => label(copy::SEED_TEXT),
        SettingKey::Thickness => label(copy::THICKNESS),
        _ => None,
    }
}

impl SettingsView {
    /// Choose the card at `index` of the row, or save the look in use. The
    /// older Hangar, whose card is Hangar's, changes to it when pressed.
    pub(in crate::ui) fn choose_preset(&mut self, index: usize) -> SettingsOutcome {
        if index == save_place(&self.model) {
            return SettingsOutcome::action(SettingsAction::SavePreset);
        }
        if self.model.settings.is_locked(SettingKey::Preset) {
            return SettingsOutcome::unchanged();
        }
        let look = &self.model.settings.look;
        let as_offered = look.user_preset.is_some() || look.preset == look.preset.offered();
        if as_offered && chosen_preset(&self.model) == Some(index) {
            return SettingsOutcome::redraw(true);
        }
        let change = match (PRESETS.get(index), copy::PRESET_CHOICES.get(index)) {
            (Some(preset), Some(name)) => {
                Some((vec![Edit::Preset(*preset)], choice_step(copy::PRESET_STEP).with_copy("choice", *name)))
            }
            _ => index.checked_sub(SAVED_FROM).and_then(|at| saved_preset_edits(&self.model, at, self.catalog)),
        };
        match change {
            Some(change) => self.commit_edits(change, Some(RowId::Preset)),
            None => SettingsOutcome::unchanged(),
        }
    }
}
