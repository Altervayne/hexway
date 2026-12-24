//! The richer controls a few rows draw: the field a thickness of its own is
//! typed in, and the accent swatches.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::{THICKNESS_FIELD_WIDTH, accent_cells};
use super::copy;
use super::rows::RowId;
use super::target::Target;
use super::values::custom_thickness;
use crate::config::{AccentSeed, CuratedAccent};
use crate::locale::TextKey;
use crate::render::theme::{AccentPreset, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{
    FIELD_HEIGHT, FieldLook, Swatch, SwatchFill, draw_swatches, draw_text_field, swatch_cells,
};

/// The curated accents, in the order the swatches show them.
pub(in crate::ui) const ACCENTS: [(CuratedAccent, AccentPreset, TextKey); 6] = [
    (
        CuratedAccent::Corridor,
        AccentPreset::Corridor,
        copy::ACCENT_CORRIDOR,
    ),
    (
        CuratedAccent::Signal,
        AccentPreset::Signal,
        copy::ACCENT_SIGNAL,
    ),
    (CuratedAccent::Ion, AccentPreset::Ion, copy::ACCENT_ION),
    (
        CuratedAccent::Verdant,
        AccentPreset::Verdant,
        copy::ACCENT_VERDANT,
    ),
    (
        CuratedAccent::Nebula,
        AccentPreset::Nebula,
        copy::ACCENT_NEBULA,
    ),
    (CuratedAccent::Mono, AccentPreset::Mono, copy::ACCENT_MONO),
];

impl SettingsView {
    /// The custom accent as written, when the accent is one.
    pub(in crate::ui) fn custom_accent_text(&self) -> String {
        match self.model.settings.look.accent {
            seed @ AccentSeed::Custom { .. } => seed.canonical_text(),
            AccentSeed::Curated(_) => String::new(),
        }
    }

    /// The swatch the accent is: a curated one's place, or Custom's.
    pub(in crate::ui) fn chosen_swatch(&self) -> usize {
        match self.model.settings.look.accent {
            AccentSeed::Curated(curated) => ACCENTS
                .iter()
                .position(|(accent, _, _)| *accent == curated)
                .unwrap_or(0),
            AccentSeed::Custom { .. } => ACCENTS.len(),
        }
    }

    /// The field after the thickness choice, from `left`.
    pub(in crate::ui) fn draw_thickness_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        row: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let field = LogicalRect {
            left,
            top: row.top,
            right: left + THICKNESS_FIELD_WIDTH,
            bottom: row.top + FIELD_HEIGHT,
        };
        let current = custom_thickness(&self.model)
            .map(|value| value.to_string())
            .unwrap_or_default();
        let editing = self
            .field
            .as_ref()
            .filter(|edit| edit.row == Some(RowId::Thickness))
            .map(|edit| &edit.edit);
        let look = FieldLook {
            text: &current,
            placeholder: "",
            editing,
            refused: self
                .note
                .as_ref()
                .is_some_and(|(row, _)| *row == RowId::Thickness),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        let unit = LogicalRect {
            left: field.right + 6.0,
            right: row.right,
            ..field
        };
        context.draw_text(
            self.catalog.text(copy::UNIT_DIP),
            TextStyle::Caption,
            unit,
            palette.text_tertiary,
            TextAlignment::Leading,
        )?;
        self.field_hit(context, palette, field, RowId::Thickness, disabled)
    }

    /// The six accents and Custom.
    pub(in crate::ui) fn draw_accent_swatches(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let mut swatches: Vec<Swatch<'_>> = ACCENTS
            .iter()
            .map(|(accent, preset, name)| Swatch {
                name: catalog.text(*name),
                fill: SwatchFill::Colour(self.model.colours.drawn_accent(*accent).unwrap_or_else(|| preset.swatch())),
            })
            .collect();
        swatches.push(Swatch {
            name: catalog.text(copy::CUSTOM_SWATCH),
            fill: SwatchFill::Custom,
        });
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let cells = accent_cells(&measure, catalog);
        let cells = swatch_cells((bounds.left, bounds.top), &cells, bounds.width());
        let hovered = match self.hover {
            Some(Target::Swatch(index)) => Some(index),
            _ => None,
        };
        let chosen = Some(self.chosen_swatch());
        draw_swatches(
            context, palette, &cells, &swatches, chosen, hovered, disabled,
        )?;
        for (index, cell) in cells.into_iter().enumerate() {
            let target = Target::Swatch(index);
            if self.shows_focus(target) {
                crate::ui::controls::draw_focus_ring(context, palette, self.style, cell, 6.0)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
    }
}
