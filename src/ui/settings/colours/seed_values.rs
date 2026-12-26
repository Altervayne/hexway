//! The seeds as the editor sees them: each one's slider channels and ranges
//! on its own ground, the colour it shows (the accent as chosen, the others
//! as their ground draws them, so a clamped seed shows where it really is),
//! the spans of the accent's tracks the guards refuse, and the edit a colour
//! makes, with the words the history names it by.

// -- Crate Imports --
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::row_extras::ACCENTS;
use super::super::values::choice_step;
use super::ColoursModel;
use crate::config::{AccentSeed, Edit, HexColour, LightSurfaceSetting, SurfaceSetting};
use crate::render::theme::{
    Ground, Palette, Rgb8, SURFACE_CHROMA, SURFACE_LIGHTNESS, SURFACE_LIGHTNESS_LIGHT, TEXT_CHROMA,
    TEXT_LIGHTNESS, TEXT_LIGHTNESS_LIGHT,
};
use crate::ui::controls::{ChannelRange, SeedChannel, colour_of};
use crate::ui::copy::Phrase;

/// How many samples a refused span is found from.
const REFUSAL_SAMPLES: usize = 48;

/// A seed of the theme: the accent both grounds share, and each ground's
/// own surfaces and text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Seed {
    Accent,
    Surfaces,
    Text,
    LightSurfaces,
    LightText,
    /// The colour of the glass itself.
    Lens,
}

const HUE: ChannelRange = ChannelRange {
    channel: SeedChannel::Hue,
    low: 0.0,
    high: 359.0,
};

impl Seed {
    /// The ground the seed belongs to; `None` for the accent and the lens,
    /// both grounds'.
    pub(in crate::ui) fn ground(self) -> Option<Ground> {
        match self {
            Seed::Accent | Seed::Lens => None,
            Seed::Surfaces | Seed::Text => Some(Ground::Dark),
            Seed::LightSurfaces | Seed::LightText => Some(Ground::Light),
        }
    }

    /// The seed's three sliders, in order.
    pub(in crate::ui) fn channels(self) -> [ChannelRange; 3] {
        let range = |channel, (low, high)| ChannelRange { channel, low, high };
        let surface = |lightness| [HUE, range(SeedChannel::Chroma, (0.0, SURFACE_CHROMA)), range(SeedChannel::Lightness, lightness)];
        let text = |lightness| [HUE, range(SeedChannel::Chroma, (0.0, TEXT_CHROMA)), range(SeedChannel::Lightness, lightness)];
        match self {
            Seed::Accent => [
                HUE,
                range(SeedChannel::Saturation, (0.0, 1.0)),
                range(SeedChannel::Lightness, (0.20, 0.95)),
            ],
            Seed::Lens => [HUE, range(SeedChannel::Saturation, (0.0, 1.0)), range(SeedChannel::Lightness, (0.0, 1.0))],
            Seed::Surfaces => surface(SURFACE_LIGHTNESS),
            Seed::Text => text(TEXT_LIGHTNESS),
            Seed::LightSurfaces => surface(SURFACE_LIGHTNESS_LIGHT),
            Seed::LightText => text(TEXT_LIGHTNESS_LIGHT),
        }
    }

    /// The colour the seed shows: the accent and the lens as chosen, the
    /// others as their own ground draws them.
    pub(in crate::ui) fn shown(self, model: &SettingsModel) -> Rgb8 {
        let colours = &model.colours;
        Rgb8::from_color(match self {
            Seed::Accent => return accent_colour(model.settings.look.accent),
            Seed::Lens => {
                let HexColour { red, green, blue } = model.settings.look.glass.lens_colour;
                return Rgb8::new(red, green, blue);
            }
            Seed::Surfaces => colours.dark.surface_base,
            Seed::Text => colours.dark.text_primary,
            Seed::LightSurfaces => colours.light.surface_base,
            Seed::LightText => colours.light.text_primary,
        })
    }

    /// The colour as a draft the application draws.
    pub(in crate::ui) fn draft(self, colour: Rgb8) -> super::SeedDraft {
        match self {
            Seed::Accent => super::SeedDraft::Accent(colour),
            Seed::Surfaces => super::SeedDraft::Surfaces(colour),
            Seed::Text => super::SeedDraft::Text(colour),
            Seed::LightSurfaces => super::SeedDraft::LightSurfaces(colour),
            Seed::LightText => super::SeedDraft::LightText(colour),
            Seed::Lens => super::SeedDraft::Lens(colour),
        }
    }

    /// Whether the seed may take `colour` where `colours` are drawn, on the
    /// surfaces of `drawn`: only the accent can be refused; the others are
    /// held in their ranges.
    pub(in crate::ui) fn takes(self, colour: Rgb8, colours: &ColoursModel, drawn: &Palette) -> bool {
        self != Seed::Accent || colours.accent_verdict(drawn, colour).is_ok()
    }

    /// The edit writing `colour` as the seed, and its words.
    pub(in crate::ui) fn edit(self, colour: Rgb8) -> (Vec<Edit>, Phrase) {
        let hex = HexColour {
            red: colour.red,
            green: colour.green,
            blue: colour.blue,
        };
        let (edit, step) = match self {
            Seed::Accent => (
                Edit::Accent(AccentSeed::Custom {
                    red: colour.red,
                    green: colour.green,
                    blue: colour.blue,
                }),
                copy::ACCENT_STEP,
            ),
            Seed::Surfaces => (
                Edit::Surfaces(SurfaceSetting::Custom(hex)),
                copy::SURFACES_STEP,
            ),
            Seed::Text => (Edit::Text(hex), copy::TEXT_STEP),
            Seed::LightSurfaces => (Edit::LightSurfaces(LightSurfaceSetting::Custom(hex)), copy::SURFACES_STEP),
            Seed::LightText => (Edit::LightText(hex), copy::TEXT_STEP),
            Seed::Lens => (Edit::LensColour(hex), copy::LENS_COLOUR_STEP),
        };
        let label = choice_step(step).with("choice", hex.canonical_text());
        (vec![edit], label)
    }
}

/// An accent seed's own colour: a curated accent's swatch, or the custom
/// colour.
fn accent_colour(accent: AccentSeed) -> Rgb8 {
    match accent {
        AccentSeed::Curated(curated) => ACCENTS
            .iter()
            .find(|(kept, _, _)| *kept == curated)
            .map_or(Rgb8::new(0, 0, 0), |(_, preset, _)| Rgb8::from_color(preset.swatch())),
        AccentSeed::Custom { red, green, blue } => Rgb8::new(red, green, blue),
    }
}

/// The spans of channel `index`'s track, as fractions, where `seed` would
/// be refused where `colours` are drawn, on the surfaces of `drawn`, with the
/// other channels at `values`.
pub(in crate::ui) fn refused_spans(
    (seed, colours, drawn): (Seed, &ColoursModel, &Palette),
    values: [f32; 3],
    index: usize,
) -> Vec<(f32, f32)> {
    if seed != Seed::Accent {
        return Vec::new();
    }
    let channels = seed.channels();
    let mut spans: Vec<(f32, f32)> = Vec::new();
    let step = 1.0 / REFUSAL_SAMPLES as f32;
    for sample in 0..=REFUSAL_SAMPLES {
        let fraction = sample as f32 * step;
        let mut at = values;
        at[index] = channels[index].value_at(fraction);
        if seed.takes(colour_of(at, &channels), colours, drawn) {
            continue;
        }
        let from = (fraction - step / 2.0).max(0.0);
        let to = (fraction + step / 2.0).min(1.0);
        match spans.last_mut() {
            Some(last) if (last.1 - from).abs() < step / 4.0 => last.1 = to,
            _ => spans.push((from, to)),
        }
    }
    spans
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ColoursModel, Seed, refused_spans};
    use crate::render::theme::{Palette, Rgb8};
    use crate::ui::controls::{channel_values, colour_of};
    use crate::ui::settings::test_model::model;

    #[test]
    fn the_corridor_seeds_show_the_brand_colours_and_keep_their_place() {
        let model = model();
        assert_eq!(Seed::Accent.shown(&model), Rgb8::new(0xF2, 0x8C, 0x28));
        assert_eq!(Seed::Surfaces.shown(&model), Rgb8::new(0x15, 0x12, 0x0E));
        assert_eq!(Seed::LightSurfaces.shown(&model), Rgb8::from_color(Palette::CORRIDOR_LIGHT.surface_base));
        for seed in [Seed::Accent, Seed::Surfaces, Seed::Text, Seed::LightSurfaces, Seed::LightText, Seed::Lens] {
            let shown = seed.shown(&model);
            let channels = seed.channels();
            let back = colour_of(channel_values(shown, &channels), &channels);
            assert!(back.red.abs_diff(shown.red) <= 1, "{seed:?}");
        }
    }

    #[test]
    fn only_the_accent_has_spans_out_of_reach_and_dark_lightness_is_one() {
        let channels = Seed::Accent.channels();
        let values = channel_values(Rgb8::new(0x3C, 0xC4, 0xD8), &channels);
        let solid = ColoursModel::default();
        let lightness = refused_spans((Seed::Accent, &solid, &Palette::CORRIDOR), values, 2);
        assert!(lightness.first().is_some_and(|span| span.0 == 0.0), "{lightness:?}");
        let surfaces = Seed::Surfaces.channels();
        let warm = channel_values(Rgb8::new(0x15, 0x12, 0x0E), &surfaces);
        assert!(refused_spans((Seed::Surfaces, &solid, &Palette::CORRIDOR), warm, 2).is_empty());
    }
}
