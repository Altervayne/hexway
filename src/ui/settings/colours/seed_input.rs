//! The colours' input: a slider held, followed and let go (the draft first,
//! one write at the end, nothing when the press is lost), the fields of the
//! seeds, a new object colour and a preset's name, the page's buttons, and
//! the mode and surface families, which set the ground previewed. Each hands
//! the application at most one change.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::rows::RowId;
use super::super::style_rows::preset_edits;
use super::super::target::Target;
use super::super::values::{choice_step, option_edits};
use super::seed_draw::seed_text;
use super::{Seed, SeedDrag, entry_ground, preview_of, surface_edits};
use crate::config::{Edit, HexColour, with_object_colour};
use crate::render::LogicalPoint;
use crate::render::theme::{AccentRefusalKind, Palette, Rgb8, label_colour_on};
use crate::ui::controls::{channel_values, colour_of, fraction_at};
use crate::ui::copy::Phrase;

impl SettingsView {
    /// A press: on a track it takes the thumb there and the slider is held.
    pub(in crate::ui) fn seed_press(
        &mut self,
        target: Option<Target>,
        position: LogicalPoint,
    ) -> Option<SettingsOutcome> {
        let Some(Target::SeedTrack(seed, channel)) = target else {
            return None;
        };
        let shown = self
            .colours
            .shown
            .iter()
            .find(|(shown, _)| *shown == seed)
            .map(|(_, colour)| *colour)?;
        let values = channel_values(shown, &seed.channels());
        self.colours.drag = Some(SeedDrag {
            seed,
            channel,
            values,
        });
        self.seed_follow(position)
    }

    /// The held slider follows the pointer, stopping where the seed would be
    /// refused, and the application draws the colour it makes.
    pub(in crate::ui) fn seed_follow(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let mut drag = self.colours.drag?;
        let track = self
            .hits
            .iter()
            .find(|(_, target)| *target == Target::SeedTrack(drag.seed, drag.channel))
            .map(|(bounds, _)| *bounds)?;
        let channels = drag.seed.channels();
        let mut values = drag.values;
        values[drag.channel] = channels[drag.channel].value_at(fraction_at(track, position.x));
        let colour = colour_of(values, &channels);
        if !drag.seed.takes(colour, &self.model.colours, &self.colours.drawn) {
            return Some(SettingsOutcome::unchanged());
        }
        drag.values = values;
        self.colours.drag = Some(drag);
        Some(SettingsOutcome::action(SettingsAction::PreviewSeed(Some(
            drag.seed.draft(colour),
        ))))
    }

    /// The held slider is let go: its colour is written, as one step.
    pub(in crate::ui) fn seed_release(&mut self) -> Option<SettingsOutcome> {
        let drag = self.colours.drag.take()?;
        let colour = colour_of(drag.values, &drag.seed.channels());
        Some(self.commit_edits(drag.seed.edit(colour), Some(RowId::Seed(drag.seed))))
    }

    /// The press was lost or put back: the drawn colour goes, nothing is
    /// written.
    pub(in crate::ui) fn seed_cancel(&mut self) -> Option<SettingsOutcome> {
        self.colours.drag.take()?;
        Some(SettingsOutcome::action(SettingsAction::PreviewSeed(None)))
    }

    /// What a colours field holds when it takes the focus; `None` for a row
    /// that is not one.
    pub(in crate::ui) fn colours_field_text(&self, row: RowId) -> Option<String> {
        Some(match row {
            RowId::Seed(seed) => seed_text(&self.model, seed),
            RowId::AddObjectColour => String::new(),
            RowId::UserPreset(index) => self.preset_name(index),
            RowId::StartButtonLetters => self.letters_text(),
            _ => return self.hive_field_text(row),
        })
    }

    /// The change a colours field makes with `text`: `None` for a row that
    /// is not one, `Some(None)` when it changes nothing.
    pub(in crate::ui) fn apply_colours_field(
        &mut self,
        row: RowId,
        text: &str,
    ) -> Option<Option<SettingsOutcome>> {
        let text = text.trim();
        let parsed = HexColour::parse(text);
        let refuse = |view: &mut SettingsView, words| {
            view.note = Some((row, Phrase::new(words)));
            Some(Some(SettingsOutcome::redraw(true)))
        };
        match row {
            RowId::Seed(_) | RowId::AddObjectColour if text.is_empty() => Some(None),
            RowId::StartButtonLetters => Some(self.apply_letters(text)),
            RowId::Seed(seed) => {
                if text.eq_ignore_ascii_case(&seed_text(&self.model, seed)) {
                    return Some(None);
                }
                let Some(colour) = parsed else {
                    return refuse(self, copy::ACCENT_NOT_A_COLOUR);
                };
                let colour = Rgb8::new(colour.red, colour.green, colour.blue);
                if let (Seed::Accent, Err(refusal)) = (seed, self.model.colours.accent_verdict(&self.colours.drawn, colour)) {
                    self.colours.remedy = super::accent_remedy(row, colour, (&self.model.colours, &self.colours.drawn));
                    return refuse(self, match refusal {
                        AccentRefusalKind::TooFaint => copy::ACCENT_TOO_DARK,
                        AccentRefusalKind::NoReadableText => copy::ACCENT_UNREADABLE,
                        AccentRefusalKind::TooCloseToAlert => copy::ACCENT_NEAR_ALERT,
                    });
                }
                Some(Some(self.commit_edits(seed.edit(colour), Some(row))))
            }
            RowId::AddObjectColour => {
                let Some(colour) = parsed else {
                    return refuse(self, copy::ACCENT_NOT_A_COLOUR);
                };
                let plate = Rgb8::new(colour.red, colour.green, colour.blue);
                if label_colour_on(plate.to_color(), &Palette::CORRIDOR).is_none() {
                    self.colours.remedy = super::object_colour_remedy(plate);
                    return refuse(self, copy::OBJECT_COLOUR_UNREADABLE);
                }
                let colours = with_object_colour(&self.model.settings.look.object_colors, colour);
                let label = Phrase::new(copy::STEP_OBJECT_COLOUR).with("colour", colour.canonical_text());
                Some(Some(self.commit_edits((vec![Edit::ObjectColors(colours)], label), None)))
            }
            RowId::UserPreset(index) => {
                let preset = self.model.user_presets.get(index)?;
                if text.is_empty() || preset.name.as_deref() == Some(text) {
                    return Some(None);
                }
                let action = SettingsAction::RenamePreset {
                    id: preset.id.clone(),
                    name: text.to_owned(),
                };
                Some(Some(SettingsOutcome::action(action)))
            }
            _ => self.apply_hive_field(row, text),
        }
    }

    /// What activating a colours target does; `None` for one that is not.
    pub(in crate::ui) fn colours_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let act = SettingsOutcome::action;
        Some(match target {
            // A family previews its ground; the mode previews the one it draws.
            Target::Segment(RowId::Surfaces, index) => {
                self.model.colours.previewing = preview_of(&self.model, entry_ground(index));
                match surface_edits(&self.model, index) {
                    Some(change) => self.commit_edits(change, Some(RowId::Surfaces)),
                    None => SettingsOutcome::redraw(true),
                }
            }
            Target::Segment(RowId::Mode, index) => {
                self.model.colours.previewing = None;
                match option_edits(&self.model, RowId::Mode, index) {
                    Some(change) => self.commit_edits(change, Some(RowId::Mode)),
                    None => SettingsOutcome::redraw(true),
                }
            }
            Target::Segment(RowId::Material, index) => self.choose_material(index),
            Target::Segment(RowId::Seed(Seed::Lens), index) => self.choose_lens_swatch(index),
            Target::Button(RowId::SavePreset) => act(SettingsAction::SavePreset),
            Target::Button(RowId::ResetColours) => act(SettingsAction::ResetColours),
            Target::Line(RowId::UserPreset(index), 0) => {
                let preset = self.model.user_presets.get(index)?;
                let label = choice_step(copy::PRESET_STEP).with("choice", self.preset_name(index));
                let edits = preset_edits(&self.model, preset);
                self.commit_edits((edits, label), Some(RowId::Preset))
            }
            Target::Line(RowId::UserPreset(index), 1) => {
                let preset = self.model.user_presets.get(index)?;
                act(SettingsAction::DeletePreset(preset.id.clone()))
            }
            Target::SeedTrack(..) => SettingsOutcome::unchanged(),
            _ => return None,
        })
    }

    /// The name the user preset at `index` shows: its own, else a numbered
    /// one.
    pub(in crate::ui) fn preset_name(&self, index: usize) -> String {
        self.model
            .user_presets
            .get(index)
            .and_then(|preset| preset.name.clone())
            .unwrap_or_else(|| {
                let number = (index + 1).to_string();
                self.catalog.fill(copy::PRESET_NAMED, [&number])
            })
    }
}
