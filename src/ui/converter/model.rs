//! The converter's state as pure data: the kind shown, each field's unit and
//! text, the value each field stands for, and which field was typed in last.
//! The field typed in keeps its text exactly as typed; the other is written
//! from its value, so nothing is reformatted under the caret. The values stay
//! raw `f64`s: a unit change converts from the value, not from its six
//! figures, and a swap trades the two values as they are, so nothing rounds
//! twice. Reading, converting and writing all go through the core Start
//! answers with.

// Submodules.
mod dpi;
mod select;

// -- Crate Imports --
use self::dpi::density_text;
use super::memory::ConverterMemory;
use crate::locale::Catalog;
use crate::ui::controls::TextEdit;
use crate::ui::start::Prefill;
use crate::ui::start::converter_core::{
    CategoryRef, DEFAULT_DPI, UnitRef, convert, read_mark, read_number, result_text, units_of, value_text,
};

/// One of the window's two rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Side {
    From,
    To,
}

impl Side {
    pub(in crate::ui) fn index(self) -> usize {
        match self {
            Side::From => 0,
            Side::To => 1,
        }
    }

    pub(super) fn other(self) -> Side {
        match self {
            Side::From => Side::To,
            Side::To => Side::From,
        }
    }
}

/// What a field's text reads as.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reading {
    /// Nothing to read yet: no text, or a number only begun.
    Empty,
    Unreadable,
    Value(f64),
}

/// The converter's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ConverterModel {
    category: CategoryRef,
    units: [UnitRef; 2],
    fields: [TextEdit; 2],
    /// What each field stands for, unrounded; `None` while the field typed
    /// in is empty or unreadable, and for the other field where its unit has
    /// no such value.
    values: [Option<f64>; 2],
    edited: Side,
    /// The text of the field typed in is not a number.
    unreadable: bool,
    /// The pixel density field, and whether its text is no density.
    dpi_field: TextEdit,
    dpi_refused: bool,
    memory: ConverterMemory,
}

impl ConverterModel {
    /// The converter as `memory` last left it: the kind and units shown last,
    /// one of From. `None` only for a table holding no unit.
    pub(in crate::ui) fn opened(memory: ConverterMemory, catalog: &Catalog) -> Option<ConverterModel> {
        let category = memory.last_category()?;
        let (from, to) = memory.pair(category)?;
        let mut model = ConverterModel {
            category,
            units: [from, to],
            fields: Default::default(),
            values: [None; 2],
            edited: Side::From,
            unreadable: false,
            dpi_field: density_text(memory.dpi(), catalog),
            dpi_refused: false,
            memory,
        };
        model.set_value(Side::From, 1.0, catalog);
        Some(model)
    }

    /// Show what an answer in Start hands over: its kind, its unit and its
    /// value unrounded in From, its target or the remembered one in To, and
    /// the density it read a pixel at, the default one when it stated none
    /// (an answer with no pixel in it leaves the density alone), so the
    /// window agrees with the answer. A colour or a whole number in a
    /// base changes nothing on the unit page. Reports whether the fields
    /// changed.
    pub(in crate::ui) fn prefill(&mut self, prefill: &Prefill, catalog: &Catalog) -> bool {
        let Prefill::Unit { category, from, to, value, dpi } = *prefill else {
            return false;
        };
        let to = to.unwrap_or_else(|| self.memory.to_beside(category, from));
        // Only an answer that involves a pixel speaks of a density.
        if from.is_pixel() || to.is_pixel() {
            self.memory.set_dpi(dpi.unwrap_or(DEFAULT_DPI));
            self.write_dpi(catalog);
        }
        self.category = category;
        self.units = [from, to];
        self.remember();
        self.set_value(Side::From, value, catalog);
        true
    }

    pub(in crate::ui) fn memory(&self) -> &ConverterMemory {
        &self.memory
    }

    pub(in crate::ui) fn unit(&self, side: Side) -> UnitRef {
        self.units[side.index()]
    }

    pub(in crate::ui) fn field(&self, side: Side) -> &TextEdit {
        &self.fields[side.index()]
    }

    /// The value `side` stands for, unrounded.
    pub(in crate::ui) fn value(&self, side: Side) -> Option<f64> {
        self.values[side.index()]
    }

    /// Whether `side` is the field typed in and its text is not a number.
    pub(in crate::ui) fn is_unreadable(&self, side: Side) -> bool {
        self.unreadable && self.edited == side
    }

    pub(in crate::ui) fn dpi(&self) -> f64 {
        self.memory.dpi()
    }

    /// Edit `side`'s field with `apply`; when its text changes it becomes the
    /// field typed in and the other follows. Reports whether anything the
    /// field draws changed.
    pub(in crate::ui) fn edit(&mut self, side: Side, catalog: &Catalog, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.fields[side.index()].text().to_owned();
        let changed = apply(&mut self.fields[side.index()]);
        if self.fields[side.index()].text() != before {
            self.edited = side;
            self.read_edited(catalog);
        }
        changed
    }

    /// Step `side`'s unit by `step` through the kind's units, round the ends.
    pub(in crate::ui) fn step_unit(&mut self, side: Side, step: isize, catalog: &Catalog) -> bool {
        let listed = units_of(self.category);
        let Some(at) = listed.iter().position(|unit| *unit == self.unit(side)) else {
            return false;
        };
        let next = (at as isize + step).rem_euclid(listed.len() as isize) as usize;
        self.pick_unit(side, listed[next], catalog)
    }

    /// Trade the two units. With both values known they trade too, as they
    /// are, and both fields show them; otherwise the text typed in moves to
    /// From and is read in its new unit.
    pub(in crate::ui) fn swap(&mut self, catalog: &Catalog) {
        self.units.swap(0, 1);
        self.remember();
        match self.values {
            [Some(from), Some(to)] if !self.unreadable => {
                self.values = [Some(to), Some(from)];
                self.edited = Side::From;
                let written = |side: Side, value: f64| TextEdit::with_text(&value_text(value, self.unit(side), catalog));
                self.fields = [written(Side::From, to), written(Side::To, from)];
            }
            _ => {
                let typed = self.fields[self.edited.index()].text().to_owned();
                self.fields[Side::From.index()] = TextEdit::with_text(&typed);
                self.edited = Side::From;
                self.read_edited(catalog);
            }
        }
    }

    /// The result with its unit, exactly as Start copies the same
    /// conversion; `None` while there is no result.
    pub(in crate::ui) fn copy_text(&self, catalog: &Catalog) -> Option<String> {
        if self.unreadable || self.values[0].is_none() || (self.dpi_refused && self.shows_dpi()) {
            return None;
        }
        let result = self.value(Side::To)?;
        Some(result_text(result, self.unit(Side::To), catalog).replace('\u{a0}', " "))
    }

    /// Write the field not typed in again where `catalog` would write its
    /// value otherwise, as after a change of language. Reports whether it
    /// changed.
    pub(in crate::ui) fn refresh(&mut self, catalog: &Catalog) -> bool {
        let written = self.written_other(catalog);
        let other = &mut self.fields[self.edited.other().index()];
        if other.text() == written {
            return false;
        }
        *other = TextEdit::with_text(&written);
        true
    }

    /// Show `value` in `side`, unrounded underneath, and the other side's.
    fn set_value(&mut self, side: Side, value: f64, catalog: &Catalog) {
        self.edited = side;
        self.unreadable = false;
        self.values[side.index()] = Some(value);
        self.fields[side.index()] = TextEdit::with_text(&value_text(value, self.unit(side), catalog));
        self.follow(catalog);
    }

    /// Read the field typed in, then convert it into the other.
    fn read_edited(&mut self, catalog: &Catalog) {
        let side = self.edited;
        let (value, unreadable) = match reading(self.fields[side.index()].text(), self.unit(side), catalog) {
            Reading::Empty => (None, false),
            Reading::Unreadable => (None, true),
            Reading::Value(value) => (Some(value), false),
        };
        self.values[side.index()] = value;
        self.unreadable = unreadable;
        self.follow(catalog);
    }

    /// Convert the value typed in into the other field, and write it there.
    fn follow(&mut self, catalog: &Catalog) {
        let (side, other) = (self.edited, self.edited.other());
        let converted = self.values[side.index()].and_then(|value| convert(value, self.unit(side), self.unit(other), self.dpi()));
        self.values[other.index()] = converted;
        self.fields[other.index()] = TextEdit::with_text(&self.written_other(catalog));
    }

    /// The other field's text: its value, nothing while the field typed in
    /// is empty, and "-" when there is no value to show.
    fn written_other(&self, catalog: &Catalog) -> String {
        match (self.values[self.edited.other().index()], self.values[self.edited.index()]) {
            (Some(value), _) => value_text(value, self.unit(self.edited.other()), catalog),
            (None, None) if !self.unreadable => String::new(),
            _ => "-".to_owned(),
        }
    }

    fn remember(&mut self) {
        let [from, to] = self.units;
        self.memory.remember(self.category, from, to);
    }
}

/// What `text` reads as in `unit`, the language's way, spaces anywhere left
/// out; a gas mark reads as Start reads one. A sign or a decimal mark alone
/// is a number begun, read as nothing yet.
fn reading(text: &str, unit: UnitRef, catalog: &Catalog) -> Reading {
    let compact: String = text.chars().filter(|character| !character.is_whitespace()).collect();
    let unsigned = compact.strip_prefix(['-', '+']).unwrap_or(&compact);
    let decimal_mark = unsigned == "." || (unsigned == "," && catalog.decimal() == ',');
    if unsigned.is_empty() || decimal_mark {
        return Reading::Empty;
    }
    let value = match unit.is_table() {
        true => read_mark(text, catalog),
        false => read_number(&compact, catalog).and_then(|(value, rest)| rest.is_empty().then_some(value)),
    };
    match value {
        Some(value) if value.is_finite() => Reading::Value(value),
        _ => Reading::Unreadable,
    }
}
