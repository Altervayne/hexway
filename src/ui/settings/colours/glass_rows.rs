//! Glass on Appearance, as rules: its card shows while the style is glass;
//! the lens's colour waits on the lens; the colours glass has of its own wait
//! while it is on; and while glass shows as solid colour, the card says why
//! and what would bring it back, its rows staying live.

// -- Crate Imports --
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::row_rule::{Reason, Revealer};
use super::super::rows::RowId;
use super::Seed;
use crate::config::MaterialToken;
use crate::locale::TextKey;
use crate::render::SolidReason;
use crate::ui::copy::Phrase;

/// What reveals row `id` while glass is off: the bar's style.
pub(in crate::ui) fn glass_revealer(model: &SettingsModel, id: RowId) -> Option<Revealer> {
    let hidden = matches!(id, RowId::Material | RowId::Seed(Seed::Lens)) && !model.settings.look.glass.is_on();
    let row = copy::BAR_STYLE.label.unwrap_or(copy::BAR_STYLE.group);
    hidden.then(|| Revealer {
        row: RowId::BarStyle,
        condition: Some(Phrase::new(copy::SHOWS_WHEN).with_copy("setting", row).with_copy("value", copy::STYLE_CHOICES[2])),
    })
}

/// What row `id` says while the look is glass.
pub(in crate::ui) fn glass_reason(model: &SettingsModel, id: RowId) -> Option<Reason> {
    let glass = &model.settings.look.glass;
    if !glass.is_on() {
        return None;
    }
    let lens = glass.material == MaterialToken::Lens;
    let (text, holds) = match id {
        RowId::BarStyle | RowId::StartStyle => (copy::GLASS_COVERS_BOTH, false),
        RowId::Seed(Seed::Lens) if !lens => (copy::ONLY_THE_LENS, true),
        RowId::Seed(Seed::Lens) => return None,
        RowId::Accent | RowId::CustomAccent | RowId::Seed(Seed::Accent) if lens => (copy::GLASS_LENS_ACCENT, false),
        RowId::Accent | RowId::CustomAccent | RowId::Seed(Seed::Accent) => return None,
        RowId::Surfaces | RowId::Seed(_) => (copy::GLASS_OWN_SURFACES, true),
        _ => return None,
    };
    Some(Reason { text, link: None, holds })
}

/// Why glass shows as solid colour now, said atop the glass card.
pub(in crate::ui) fn solid_condition(model: &SettingsModel, id: RowId) -> Option<Reason> {
    let solid = model.glass_solid.filter(|_| id == RowId::Material)?;
    Some(Reason { text: solid_words(solid), link: None, holds: false })
}

fn solid_words(reason: SolidReason) -> TextKey {
    match reason {
        SolidReason::ContrastTheme => copy::SOLID_CONTRAST,
        SolidReason::TransparencyOff => copy::SOLID_TRANSPARENCY,
        SolidReason::EnergySaver => copy::SOLID_SAVER,
        SolidReason::RemoteSession => copy::SOLID_REMOTE,
        SolidReason::SoftwareRenderer => copy::SOLID_SOFTWARE,
        SolidReason::EffectsUnsupported => copy::SOLID_UNSUPPORTED,
        SolidReason::EffectsSlow => copy::SOLID_SLOW,
        SolidReason::Unread(_) => copy::SOLID_UNREAD,
        SolidReason::Failed => copy::SOLID_FAILED,
    }
}
