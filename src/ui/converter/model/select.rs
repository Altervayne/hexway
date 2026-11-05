//! Changing the kind the converter shows, or a unit, from outside the rows: a
//! click in the rail, an arrow in it, a hit of its search, a pick in the unit
//! picker. A kind opens on the pair of units it last showed, and the number in
//! From carries over when it reads in the new unit.

// -- Crate Imports --
use super::{ConverterModel, Reading, Side, reading};
use crate::locale::Catalog;
use crate::ui::start::converter_core::{CategoryRef, UnitRef};

impl ConverterModel {
    pub(in crate::ui) fn category(&self) -> CategoryRef {
        self.category
    }

    /// Show `category` with the pair of units it last showed. Reports whether
    /// the kind changed.
    pub(in crate::ui) fn select_category(&mut self, category: CategoryRef, catalog: &Catalog) -> bool {
        if category == self.category {
            return false;
        }
        self.remember();
        self.category = category;
        if let Some((from, to)) = self.memory.pair(category) {
            self.units = [from, to];
        }
        self.remember();
        self.carry_from(catalog);
        true
    }

    /// Show `unit` in From, in its own kind; To is the kind's last one, or
    /// its other when that is `unit` itself. Reports whether anything changed.
    pub(in crate::ui) fn select_unit(&mut self, unit: UnitRef, catalog: &Catalog) -> bool {
        let changed_kind = self.select_category(unit.category(), catalog);
        if self.unit(Side::From) == unit {
            return changed_kind;
        }
        self.units = [unit, self.memory.to_beside(self.category, unit)];
        self.remember();
        self.carry_from(catalog);
        true
    }

    /// Show `unit` in `side`. Reports whether the unit changed.
    pub(in crate::ui) fn pick_unit(&mut self, side: Side, unit: UnitRef, catalog: &Catalog) -> bool {
        if unit == self.unit(side) {
            return false;
        }
        self.units[side.index()] = unit;
        self.remember();
        // A value read keeps its number in the new unit; a text unread is
        // read again, since the new unit may take it.
        match self.values[self.edited.index()] {
            Some(_) => self.follow(catalog),
            None => self.read_edited(catalog),
        }
        true
    }

    /// Read what From holds in its unit and convert it, or start again at
    /// one when it reads as nothing or as no number there.
    fn carry_from(&mut self, catalog: &Catalog) {
        self.edited = Side::From;
        let text = self.fields[Side::From.index()].text();
        match reading(text, self.unit(Side::From), catalog) {
            Reading::Value(_) => self.read_edited(catalog),
            Reading::Empty | Reading::Unreadable => self.set_value(Side::From, 1.0, catalog),
        }
    }
}
