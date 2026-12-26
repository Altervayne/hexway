//! What a refused colour offers instead: an accent too close to the alert
//! gets the two of its lightness on either side of the alert's hue, any
//! other refusal the nearest readable colour of its own hue. Taking one
//! writes it, as the step typing it would have.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::outcome::SettingsOutcome;
use super::super::rows::RowId;
use super::super::target::Target;
use super::super::values::choice_step;
use super::{ColoursModel, Seed};
use crate::config::{AccentSeed, Edit, HexColour, with_object_colour};
use crate::render::theme::{
    Hsl, Palette, Rgb8, accent_suggestions, label_colour_on,
};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::locale::TextKey;
use crate::ui::copy::{Phrase, fit_value};

/// How finely the nearest readable lightness is searched, either way.
const LIGHTNESS_STEP: f32 = 0.005;

/// What a typed accent can be refused for.
const ACCENT_REFUSALS: [TextKey; 4] = [
    copy::ACCENT_NOT_A_COLOUR,
    copy::ACCENT_TOO_DARK,
    copy::ACCENT_UNREADABLE,
    copy::ACCENT_NEAR_ALERT,
];

/// The refusals the colour field of `row` can show, and whether one comes
/// with a remedy on the line under it: the room its row keeps.
pub(in crate::ui) fn refusals_of(row: RowId) -> (&'static [TextKey], bool) {
    match row {
        RowId::Seed(Seed::Accent) | RowId::CustomAccent => (&ACCENT_REFUSALS, true),
        RowId::AddObjectColour => (&[copy::ACCENT_NOT_A_COLOUR, copy::OBJECT_COLOUR_UNREADABLE], true),
        RowId::Seed(_) => (&[copy::ACCENT_NOT_A_COLOUR], false),
        _ => (&[], false),
    }
}

/// The colours a refused one offers, for the row it was typed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Remedy {
    pub(in crate::ui) row: RowId,
    pub(in crate::ui) colours: Vec<Rgb8>,
    /// The one colour is the nearest readable, not a suggestion.
    pub(in crate::ui) nearest: bool,
}

/// What a refused accent offers where `colours` are drawn, on the surfaces of
/// `drawn`.
pub(in crate::ui) fn accent_remedy(row: RowId, colour: Rgb8, (colours, drawn): (&ColoursModel, &Palette)) -> Option<Remedy> {
    let passes = |candidate| colours.accent_verdict(drawn, candidate).is_ok();
    let suggestions: Vec<Rgb8> = accent_suggestions(drawn, colour).into_iter().filter(|suggested| passes(*suggested)).collect();
    if !suggestions.is_empty() {
        return Some(Remedy {
            row,
            colours: suggestions,
            nearest: false,
        });
    }
    let nearest = nearest_lightness(colour, passes)?;
    Some(Remedy {
        row,
        colours: vec![nearest],
        nearest: true,
    })
}

/// What a refused tile or hive colour offers: the nearest one a label reads
/// on.
pub(in crate::ui) fn object_colour_remedy(colour: Rgb8) -> Option<Remedy> {
    let nearest = nearest_lightness(colour, |candidate| {
        label_colour_on(candidate.to_color(), &Palette::CORRIDOR).is_some()
    })?;
    Some(Remedy {
        row: RowId::AddObjectColour,
        colours: vec![nearest],
        nearest: true,
    })
}

/// `colour` at the passing lightness nearest its own, hue and saturation
/// kept; `None` when no lightness passes.
pub(in crate::ui) fn nearest_lightness(colour: Rgb8, passes: impl Fn(Rgb8) -> bool) -> Option<Rgb8> {
    let hsl = colour.to_hsl();
    let at = |lightness: f32| {
        Hsl {
            lightness: lightness.clamp(0.0, 1.0),
            ..hsl
        }
        .to_rgb8()
    };
    let steps = (1.0 / LIGHTNESS_STEP).ceil() as u32;
    (1..=steps).find_map(|step| {
        let by = step as f32 * LIGHTNESS_STEP;
        [hsl.lightness + by, hsl.lightness - by]
            .into_iter()
            .filter(|lightness| (0.0..=1.0).contains(lightness))
            .map(at)
            .find(|candidate| passes(*candidate))
    })
}

impl SettingsView {
    /// Draw what the refused colour of `row` offers, from `left` on the
    /// line under its note, the hint trimmed to the line.
    pub(in crate::ui) fn draw_remedy(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (row, left): (RowId, f32),
        line: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(remedy) = self.colours.remedy.clone().filter(|remedy| remedy.row == row) else {
            return Ok(());
        };
        let mut left = left;
        for colour in remedy.colours {
            let target = Target::UseColour(row, colour);
            if remedy.nearest {
                let label = self.catalog.text(copy::USE_NEAREST).to_owned();
                let action = LogicalRect { left, ..line };
                self.draw_text_action(context, palette, action, &label, target)?;
                let hint = LogicalRect {
                    left: left + context.measure_text(&label, TextStyle::Caption).width.ceil() + 20.0,
                    ..line
                };
                let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
                let words = fit_value(self.catalog.text(copy::NEAREST_HINT), hint.right - hint.left, str::to_owned, measure);
                context.draw_text(&words, TextStyle::Caption, hint, palette.text_tertiary, TextAlignment::Leading)?;
                break;
            }
            let swatch = Shape::Hexagon {
                bounds: LogicalRect {
                    left,
                    top: line.top + 1.0,
                    right: left + 18.0,
                    bottom: line.top + 17.0,
                },
                point_depth: 4.5,
                axis: ShapeAxis::Horizontal,
            };
            context.fill_shape(&swatch, Fill::Solid(colour.to_color()))?;
            context.outline_shape(&swatch, palette.stroke_strong)?;
            let text = hex_of(colour).canonical_text();
            let action = LogicalRect {
                left: left + 22.0,
                ..line
            };
            self.draw_text_action(context, palette, action, &text, target)?;
            let width = context.measure_text(&text, TextStyle::Caption).width;
            left += 22.0 + width.ceil() + 12.0 + 12.0;
        }
        Ok(())
    }

    /// Take a colour a refusal offered: the step typing it would have made.
    pub(in crate::ui) fn use_colour(&mut self, row: RowId, colour: Rgb8) -> SettingsOutcome {
        self.note = None;
        self.colours.remedy = None;
        let hex = hex_of(colour);
        match row {
            RowId::Seed(seed) => self.commit_edits(seed.edit(colour), Some(row)),
            RowId::CustomAccent => {
                let seed = AccentSeed::Custom {
                    red: colour.red,
                    green: colour.green,
                    blue: colour.blue,
                };
                let label = choice_step(copy::ACCENT_STEP).with("choice", seed.canonical_text());
                self.commit_edits((vec![Edit::Accent(seed)], label), Some(RowId::Accent))
            }
            RowId::AddObjectColour => {
                let colours = with_object_colour(&self.model.settings.look.object_colors, hex);
                let label = Phrase::new(copy::STEP_OBJECT_COLOUR).with("colour", hex.canonical_text());
                self.commit_edits((vec![Edit::ObjectColors(colours)], label), None)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }
}

fn hex_of(colour: Rgb8) -> HexColour {
    HexColour {
        red: colour.red,
        green: colour.green,
        blue: colour.blue,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ColoursModel, accent_remedy, nearest_lightness, object_colour_remedy};
    use crate::render::theme::{Palette, Rgb8, accent_verdict_on};
    use crate::ui::settings::colours::Seed;
    use crate::ui::settings::rows::RowId;

    #[test]
    fn a_dark_accent_offers_the_nearest_readable_of_its_own_hue() {
        let dark = Rgb8::new(0x30, 0x20, 0x60);
        let row = RowId::Seed(Seed::Accent);
        let remedy = accent_remedy(row, dark, (&ColoursModel::default(), &Palette::CORRIDOR)).expect("a remedy");
        assert!(remedy.nearest);
        let offered = remedy.colours[0];
        assert!(accent_verdict_on(&Palette::CORRIDOR, offered).is_ok());
        let (hue, offered_hue) = (dark.to_hsl().hue, offered.to_hsl().hue);
        assert!((hue - offered_hue).abs() < 2.0, "{hue} {offered_hue}");
        assert!(offered.to_hsl().lightness > dark.to_hsl().lightness);
    }

    #[test]
    fn an_accent_near_the_alert_offers_two_suggestions_that_pass() {
        let near_alert = Rgb8::new(0xE0, 0x53, 0x3B);
        let row = RowId::Seed(Seed::Accent);
        let remedy = accent_remedy(row, near_alert, (&ColoursModel::default(), &Palette::CORRIDOR)).expect("a remedy");
        assert!(!remedy.nearest);
        assert!(!remedy.colours.is_empty());
        for colour in remedy.colours {
            assert!(accent_verdict_on(&Palette::CORRIDOR, colour).is_ok(), "{colour:?}");
        }
    }

    #[test]
    fn the_nearest_lightness_keeps_a_passing_colour_out_of_reach_when_none_passes() {
        assert_eq!(nearest_lightness(Rgb8::new(10, 10, 10), |_| false), None);
        let offered = object_colour_remedy(Rgb8::new(0x80, 0x80, 0x80));
        assert!(offered.is_none_or(|remedy| remedy.nearest));
    }
}
