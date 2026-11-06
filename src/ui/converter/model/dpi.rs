//! The pixel density field: the density a pixel is read at, shown while a
//! pixel is one of the two units. A whole number from 1 to 9600; text outside
//! that is refused, which keeps the last good density in the conversion and
//! takes Copy away until the text reads again.

// -- Crate Imports --
use super::ConverterModel;
use crate::locale::Catalog;
use crate::ui::controls::TextEdit;
use crate::ui::start::converter_core::{dpi_in_range, read_number, shown};

/// The density `text` writes in `catalog`'s numbers, if it writes one the
/// conversion can use: a whole number in range, spaces left out.
fn read_density(text: &str, catalog: &Catalog) -> Option<f64> {
    let compact: String = text.chars().filter(|character| !character.is_whitespace()).collect();
    let (density, rest) = read_number(&compact, catalog)?;
    (rest.is_empty() && density.fract() == 0.0 && dpi_in_range(density)).then_some(density)
}

/// The field's text for `dpi`.
pub(super) fn density_text(dpi: f64, catalog: &Catalog) -> TextEdit {
    TextEdit::with_text(&shown(dpi, catalog))
}

impl ConverterModel {
    /// Whether the density field shows: a pixel is one of the two units.
    pub(in crate::ui) fn shows_dpi(&self) -> bool {
        self.units.iter().any(|unit| unit.is_pixel())
    }

    pub(in crate::ui) fn dpi_field(&self) -> &TextEdit {
        &self.dpi_field
    }

    /// Whether the density field holds text that is no density.
    pub(in crate::ui) fn is_dpi_refused(&self) -> bool {
        self.dpi_refused
    }

    /// Edit the density field with `apply`. A density in range is the one
    /// pixels are read at from then on, and the field not typed in follows it.
    /// Reports whether anything the field draws changed.
    pub(in crate::ui) fn edit_dpi(&mut self, catalog: &Catalog, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.dpi_field.text().to_owned();
        let changed = apply(&mut self.dpi_field);
        if self.dpi_field.text() == before {
            return changed;
        }
        match read_density(self.dpi_field.text(), catalog) {
            Some(density) => {
                self.dpi_refused = false;
                self.memory.set_dpi(density);
                self.follow(catalog);
            }
            None => self.dpi_refused = true,
        }
        changed
    }

    /// Show the density in use in the field, as after an answer states one.
    pub(super) fn write_dpi(&mut self, catalog: &Catalog) {
        self.dpi_field = density_text(self.memory.dpi(), catalog);
        self.dpi_refused = false;
    }
}
