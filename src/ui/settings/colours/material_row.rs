//! Appearance's Material row: the three glasses as painted pictures beside
//! each other, each in the tint it is drawn with now. A click, or Space and
//! Enter, chooses one and applies it at once; the arrows move along them, and
//! the row is one Tab stop.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::picture_cells::{PICTURE_HEIGHT, PictureCell, PictureCells};
use super::super::pictures::Picture;
use super::super::rows::RowId;
use super::super::values::choice_step;
use super::live_ground;
use crate::config::{Edit, MaterialToken, SettingKey};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::{Ground, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};

/// The materials the row offers, in its order, which its words follow.
pub(super) const MATERIALS: [MaterialToken; 3] = [MaterialToken::Frosted, MaterialToken::Smoked, MaterialToken::Lens];

/// What each material is on `ground`.
fn words_on(ground: Ground) -> [TextKey; 3] {
    let [frosted, smoked, lens] = copy::MATERIAL_WORDS;
    [frosted, if ground == Ground::Light { copy::SMOKED_LIGHT_WORDS } else { smoked }, lens]
}

/// How the pictures stand in `width`.
pub(in crate::ui) fn material_cells(ground: Ground, width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> PictureCells {
    PictureCells::of(width, (&copy::MATERIAL_CHOICES, &words_on(ground), 1), measure, catalog)
}

/// The material chosen, by its place in the row.
pub(in crate::ui) fn material_chosen(model: &SettingsModel) -> Option<usize> {
    MATERIALS.iter().position(|material| *material == model.settings.look.glass.material)
}

impl SettingsView {
    /// Choose the material at `index` of the row.
    pub(super) fn choose_material(&mut self, index: usize) -> SettingsOutcome {
        let Some(&material) = MATERIALS.get(index) else {
            return SettingsOutcome::unchanged();
        };
        if self.model.settings.is_locked(SettingKey::Material) {
            return SettingsOutcome::unchanged();
        }
        if material_chosen(&self.model) == Some(index) {
            return SettingsOutcome::redraw(true);
        }
        let label = choice_step(copy::MATERIAL_STEP).with_copy("choice", copy::MATERIAL_CHOICES[index]);
        self.commit_edits((vec![Edit::Material(material)], label), Some(RowId::Material))
    }

    /// Draw the materials in `bounds`, and record where each answers.
    pub(super) fn draw_materials(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let cells = material_cells(live_ground(&self.model), bounds.width(), &measure, self.catalog);
        let Some(glass) = self.model.colours.glass else {
            return Ok(());
        };
        for (index, sample) in glass.samples.iter().enumerate() {
            let cell = PictureCell {
                bounds: cells.cell(index, bounds.left, bounds.top),
                height: PICTURE_HEIGHT,
                place: (RowId::Material, index),
                picture: Picture::Material(Box::new(*sample)),
                name: self.catalog.text(copy::MATERIAL_CHOICES[index]),
                words: &cells.words[index],
                chosen: material_chosen(&self.model) == Some(index),
                disabled,
                answers: !disabled,
            };
            self.draw_picture_cell(context, palette, cell)?;
        }
        Ok(())
    }
}
