//! The lines the colours say on their rows when what is drawn is not what
//! the files hold: an accent refused on the surfaces and text it would be
//! drawn on, with the one standing in for it, a surface or text seed held in
//! its range, with the colour it is drawn with, and the line locking the
//! surfaces row's light half.

// -- Crate Imports --
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::row_extras::ACCENTS;
use super::super::rows::RowId;
use super::super::style_rows::style_note;
use super::Seed;
use crate::config::{AccentRefusal, AccentSeed, LightSurfaceSetting, SettingKey};
use crate::locale::Catalog;

/// The line `id`'s row says before its help, when it is a colours row and
/// what is drawn differs from what is written.
pub(in crate::ui) fn colour_note(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let look = &model.settings.look;
    match id {
        RowId::Accent | RowId::CustomAccent | RowId::Seed(Seed::Accent) => {
            let refused = look.accent_refused?;
            let template = match refused.reason {
                AccentRefusal::TooFaint => copy::ACCENT_REFUSED_DARK,
                AccentRefusal::NoReadableText => copy::ACCENT_REFUSED_UNREADABLE,
                AccentRefusal::TooCloseToAlert => copy::ACCENT_REFUSED_ALERT,
            };
            let asked = accent_name(refused.asked, catalog);
            Some(catalog.fill(template, [&asked, &accent_name(look.accent, catalog)]))
        }
        RowId::Seed(Seed::Surfaces) => {
            let written = match look.surfaces {
                crate::config::SurfaceSetting::Custom(colour) => colour,
                crate::config::SurfaceSetting::Family(_) => return None,
            };
            let used = look.surfaces_used?;
            Some(catalog.fill(copy::SEED_CLAMPED, [&used.canonical_text(), &written.canonical_text()]))
        }
        RowId::Seed(Seed::Text) => {
            let (written, used) = (look.text?, look.text_used?);
            Some(catalog.fill(copy::SEED_CLAMPED, [&used.canonical_text(), &written.canonical_text()]))
        }
        RowId::Seed(Seed::LightSurfaces) => {
            let written = match look.light_surfaces {
                LightSurfaceSetting::Custom(colour) => colour,
                LightSurfaceSetting::Family(_) => return None,
            };
            let used = look.light_surfaces_used?;
            Some(catalog.fill(copy::SEED_CLAMPED, [&used.canonical_text(), &written.canonical_text()]))
        }
        RowId::Seed(Seed::LightText) => {
            let (written, used) = (look.light_text?, look.light_text_used?);
            Some(catalog.fill(copy::SEED_CLAMPED, [&used.canonical_text(), &written.canonical_text()]))
        }
        // The light half's lock, while the dark half's own does not stand in.
        RowId::Surfaces => {
            let line = model.settings.lock(SettingKey::LightSurfaces)?;
            Some(catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [&line.text()]))
        }
        _ => style_note(model, id, catalog),
    }
}

/// An accent as the settings name it: a curated one by its name, a custom
/// one by its `#RRGGBB`.
fn accent_name(accent: AccentSeed, catalog: &Catalog) -> String {
    match accent {
        AccentSeed::Curated(curated) => ACCENTS
            .iter()
            .find(|(kept, _, _)| *kept == curated)
            .map_or_else(|| accent.canonical_text(), |(_, _, name)| catalog.text(*name).to_owned()),
        AccentSeed::Custom { .. } => accent.canonical_text(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::colour_note;
    use crate::config::{AccentRefusal, AccentSeed, ConfigFile, HexColour, RefusedAccent, SurfaceSetting};
    use crate::locale::Catalog;
    use crate::ui::settings::colours::Seed;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::model_with;

    #[test]
    fn a_refused_accent_and_a_held_seed_say_what_is_drawn_instead() {
        let english = Catalog::english();
        let mut model = model_with(&ConfigFile::default());
        assert_eq!(colour_note(&model, RowId::Accent, english), None);
        model.settings.look.accent_refused = Some(RefusedAccent {
            asked: AccentSeed::Custom {
                red: 0x7A,
                green: 0x4B,
                blue: 0xC9,
            },
            reason: AccentRefusal::TooFaint,
        });
        let note = colour_note(&model, RowId::Seed(Seed::Accent), english).expect("a note");
        assert!(note.contains("#7A4BC9") && note.contains("Corridor"), "{note}");
        let written = HexColour {
            red: 0xFF,
            green: 0x80,
            blue: 0,
        };
        model.settings.look.surfaces = SurfaceSetting::Custom(written);
        model.settings.look.surfaces_used = Some(HexColour {
            red: 0x1F,
            green: 0x12,
            blue: 0x05,
        });
        let note = colour_note(&model, RowId::Seed(Seed::Surfaces), english).expect("a note");
        assert!(note.contains("#1F1205") && note.contains("#FF8000"), "{note}");
        assert_eq!(colour_note(&model, RowId::Seed(Seed::Text), english), None);
    }
}
