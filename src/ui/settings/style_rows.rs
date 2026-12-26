//! The Bar style and Start style rows. Premium and Console are each row's own;
//! Glass is one style for all of Hexway, so choosing it in either row gives it
//! to both, and choosing another style in either takes it off both, the row
//! not touched going back to the style it held. A row offers what
//! `config.ini` leaves to choose, and dims the rest: with the row's own style
//! set there, that one and Glass; with the glass switch set to standard, no
//! Glass.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::pictures::Style;
use super::rows::{RowId, RowSpec};
use super::values::choice_step;
use crate::config::{BarStyle, Edit, LookStyle, SettingKey, UserPreset};
use crate::locale::{Catalog, TextKey};
use crate::ui::copy::Phrase;

/// One choice of the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum StyleChoice {
    Own(BarStyle),
    Glass,
}

const CHOICES: [StyleChoice; 3] = [StyleChoice::Own(BarStyle::Premium), StyleChoice::Own(BarStyle::Console), StyleChoice::Glass];

impl StyleChoice {
    fn name(self) -> TextKey {
        copy::STYLE_CHOICES[CHOICES.iter().position(|choice| *choice == self).unwrap_or(0)]
    }
}

/// The style a row holds of its own, and the key that sets it; `None` for
/// any other row.
fn own(model: &SettingsModel, id: RowId) -> Option<(BarStyle, SettingKey)> {
    let styles = &model.settings.look.own_styles;
    match id {
        RowId::BarStyle => Some((styles.bar, SettingKey::BarStyle)),
        RowId::StartStyle => Some((styles.start, SettingKey::StartStyle)),
        _ => None,
    }
}

/// Whether choice `index` of the row `id` can be had; one that cannot shows
/// dimmed. Any row that is not a style's offers all it has.
pub(super) fn is_offered(model: &SettingsModel, id: RowId, index: usize) -> bool {
    let Some((style, key)) = own(model, id) else {
        return true;
    };
    let settings = &model.settings;
    let glass_off = settings.is_locked(SettingKey::Style) && !settings.look.glass.is_on();
    let own_alone = settings.is_locked(key) && !settings.is_locked(SettingKey::Style);
    CHOICES.get(index).is_some_and(|choice| match choice {
        StyleChoice::Own(offered) => !own_alone || *offered == style,
        StyleChoice::Glass => !glass_off,
    })
}

/// What a picture of choice `index` is made of.
pub(super) fn piece_of(index: usize) -> Option<Style> {
    CHOICES.get(index).map(|choice| match choice {
        StyleChoice::Own(BarStyle::Premium) => Style::Premium,
        StyleChoice::Own(BarStyle::Console) => Style::Console,
        StyleChoice::Glass => Style::Glass,
    })
}

/// Whether the person's preset in use asks for glass itself.
fn preset_is_glass(model: &SettingsModel) -> bool {
    let chosen = model.settings.look.user_preset.as_deref();
    model.user_presets.iter().any(|preset| chosen == Some(preset.id.as_str()) && asks_for_glass(preset))
}

fn asks_for_glass(preset: &UserPreset) -> bool {
    preset.look.glass.style == Some(LookStyle::Glass)
}

/// The edits choosing `preset` makes: one that asks for glass takes out a
/// standard style left from the preset before it.
pub(super) fn preset_edits(model: &SettingsModel, preset: &UserPreset) -> Vec<Edit> {
    let mut edits = vec![Edit::UserPreset(preset.id.clone())];
    if asks_for_glass(preset) && !model.settings.look.glass.is_on() {
        edits.push(Edit::Unset(SettingKey::Style));
    }
    edits
}

/// Where the style in use is in the row `id`.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    let (style, _) = own(model, id)?;
    let used = if model.settings.look.glass.is_on() { StyleChoice::Glass } else { StyleChoice::Own(style) };
    CHOICES.iter().position(|choice| *choice == used)
}

/// The edits choosing option `index` of the row `id` makes, as one step.
/// Leaving glass takes the glass switch out, and writes the standard style
/// only over a preset that asks for glass; the row's own style is written
/// only when it changes.
pub(super) fn edits(model: &SettingsModel, id: RowId, index: usize) -> Option<(Vec<Edit>, Phrase)> {
    let (held, _) = own(model, id)?;
    let choice = *CHOICES.get(index).filter(|_| is_offered(model, id, index))?;
    let StyleChoice::Own(style) = choice else {
        let label = choice_step(copy::GLASS_STYLE_STEP).with_copy("choice", choice.name());
        return Some((vec![Edit::Style(LookStyle::Glass)], label));
    };
    let mut edits = Vec::new();
    if model.settings.look.glass.is_on() {
        edits.push(if preset_is_glass(model) { Edit::Style(LookStyle::Standard) } else { Edit::Unset(SettingKey::Style) });
    }
    if style != held {
        edits.push(if id == RowId::BarStyle { Edit::BarStyle(style) } else { Edit::StartStyle(style) });
    }
    let step = if id == RowId::BarStyle { copy::BAR_STYLE.step? } else { copy::START_STYLE.step? };
    Some((edits, choice_step(step).with_copy("choice", choice.name())))
}

/// The key whose `config.ini` line locks `spec`'s row. A style row is locked
/// by the glass switch while that says glass, and by its own key only while
/// the switch is set there too: else Glass is still there to choose.
pub(super) fn locking_key(model: &SettingsModel, spec: &RowSpec) -> Option<SettingKey> {
    let locked = |key: &SettingKey| model.settings.is_locked(*key);
    if own(model, spec.id).is_none() {
        return spec.key.filter(locked);
    }
    let style = locked(&SettingKey::Style);
    if style && model.settings.look.glass.is_on() {
        return Some(SettingKey::Style);
    }
    spec.key.filter(|key| style && locked(key))
}

/// The setting `spec`'s reset takes out, and its name in a step: under glass
/// a style row gives up the glass. `None` where a reset would change nothing
/// seen: glass that comes from the preset, and a style `config.ini` holds.
pub(super) fn reset_of(model: &SettingsModel, spec: &RowSpec) -> Option<(TextKey, SettingKey)> {
    if let Some((_, key)) = own(model, spec.id) {
        if model.settings.look.glass.is_on() {
            return (!preset_is_glass(model)).then_some((copy::GLASS_STYLE_STEP, SettingKey::Style));
        }
        if model.settings.is_locked(key) {
            return None;
        }
    }
    Some((spec.step?, spec.key?))
}

/// The line of a style row that `config.ini` narrows without locking it: the
/// style it sets here, or the glass it keeps off.
pub(super) fn style_note(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let (_, key) = own(model, id)?;
    let line = |key| model.settings.lock(key).map(|line| line.text());
    if let Some(line) = line(SettingKey::Style) {
        return Some(catalog.fill(copy::GLASS_KEPT_OFF, [&line]));
    }
    line(key).map(|line| catalog.fill(copy::STYLE_SET_BESIDE_GLASS, [&line]))
}
