//! What the converter remembers for the session, past its window's close:
//! the kind it showed last, each kind's last pair of units, the density a
//! pixel is read at, and the size the person sized it to. Nothing of it is
//! written to a file. A kind never shown opens on its default pair.

// -- Crate Imports --
use super::page::{CONVERTER_MINIMUM_SIZE, CONVERTER_SIZE};
use crate::render::LogicalSize;
use crate::ui::start::converter_core::{CategoryRef, DEFAULT_DPI, UnitRef, unit_named, units_of};

/// Each kind's default pair, From then To, by catalog id; the first is the
/// kind the window opens on before any other was shown.
const DEFAULT_PAIRS: [(&str, &str); 24] = [
    ("km", "mi"),
    ("m2", "ft2"),
    ("l", "gal_us"),
    ("kg", "lb"),
    ("c", "f"),
    ("kmh", "mph"),
    ("h", "min"),
    ("gb", "gib"),
    ("mpg_us", "l100"),
    ("kcal", "kj"),
    ("kw", "hp"),
    ("bar", "psi"),
    ("newton", "lbf"),
    ("deg", "rad"),
    ("mhz", "ghz"),
    ("mah", "c_charge"),
    ("msv", "rem"),
    ("gy", "rad_dose"),
    ("bq", "ci"),
    ("roentgen", "ckg"),
    ("cd", "candlepower"),
    ("nit", "foot_lambert"),
    ("lux", "foot_candle"),
    ("lm", "klm"),
];

/// The converter's session memory.
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterMemory {
    last: Option<CategoryRef>,
    pairs: Vec<(CategoryRef, UnitRef, UnitRef)>,
    dpi: f64,
    /// The window's client size, in whole DIPs, as it was left.
    size: Option<LogicalSize>,
}

impl Default for ConverterMemory {
    fn default() -> ConverterMemory {
        ConverterMemory { last: None, pairs: Vec::new(), dpi: DEFAULT_DPI, size: None }
    }
}

impl ConverterMemory {
    /// The size the window opens at: the one it was left at, else its default,
    /// never under the minimum.
    pub fn window_size(&self) -> LogicalSize {
        let size = self.size.unwrap_or(CONVERTER_SIZE);
        LogicalSize { width: size.width.max(CONVERTER_MINIMUM_SIZE.width), height: size.height.max(CONVERTER_MINIMUM_SIZE.height) }
    }

    /// A window closed at `left` that opened at `opened`: remember `left`
    /// when the person sized it, else keep the size asked for before. A
    /// short screen opens a window smaller than was asked; closing it
    /// unsized must not shrink what is remembered.
    pub fn keep_window_size(&mut self, opened: LogicalSize, left: LogicalSize) {
        let whole = |size: LogicalSize| LogicalSize { width: size.width.round(), height: size.height.round() };
        if whole(left) != whole(opened) {
            self.size = Some(whole(left));
        }
    }

    /// The kind shown last, else the first default's.
    pub(super) fn last_category(&self) -> Option<CategoryRef> {
        self.last.or_else(|| default_pair(None).map(|(from, _)| from.category()))
    }

    /// `category`'s last pair, else its default.
    pub(super) fn pair(&self, category: CategoryRef) -> Option<(UnitRef, UnitRef)> {
        let remembered = self.pairs.iter().find(|(kind, ..)| *kind == category);
        remembered.map(|&(_, from, to)| (from, to)).or_else(|| default_pair(Some(category)))
    }

    /// The unit to convert `from` into when nothing names one: the last
    /// pair's To, or its From when that is `from` itself.
    pub(super) fn to_beside(&self, category: CategoryRef, from: UnitRef) -> UnitRef {
        match self.pair(category) {
            Some((first, second)) if second == from => first,
            Some((_, second)) => second,
            None => from,
        }
    }

    pub(super) fn remember(&mut self, category: CategoryRef, from: UnitRef, to: UnitRef) {
        self.last = Some(category);
        match self.pairs.iter_mut().find(|(kind, ..)| *kind == category) {
            Some(pair) => *pair = (category, from, to),
            None => self.pairs.push((category, from, to)),
        }
    }

    pub(super) fn dpi(&self) -> f64 {
        self.dpi
    }

    pub(super) fn set_dpi(&mut self, dpi: f64) {
        self.dpi = dpi;
    }
}

/// `category`'s default pair, the first kind's for `None`; a kind the table
/// does not name takes its first two units.
fn default_pair(category: Option<CategoryRef>) -> Option<(UnitRef, UnitRef)> {
    let named = DEFAULT_PAIRS.iter().filter_map(|(from, to)| Some((unit_named(from)?, unit_named(to)?)));
    let mut own = named.filter(|(from, _)| category.is_none_or(|category| from.category() == category));
    if let Some(pair) = own.next() {
        return Some(pair);
    }
    match category.map(units_of).unwrap_or_default().as_slice() {
        [from, to, ..] => Some((*from, *to)),
        [only] => Some((*only, *only)),
        [] => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ConverterMemory, DEFAULT_PAIRS};
    use crate::render::LogicalSize;
    use crate::ui::start::converter_core::{DEFAULT_DPI, categories, unit_named};

    #[test]
    fn every_kind_has_a_default_pair_of_two_of_its_own_units() {
        for (from, to) in DEFAULT_PAIRS {
            let (from, to) = (unit_named(from).expect(from), unit_named(to).expect(to));
            assert_eq!(from.category(), to.category(), "{} and {}", from.id(), to.id());
            assert_ne!(from, to);
        }
        let memory = ConverterMemory::default();
        let kinds = categories();
        assert_eq!(kinds.len(), DEFAULT_PAIRS.len());
        for kind in kinds {
            let (from, to) = memory.pair(kind).expect("a pair");
            assert_eq!(from.category(), kind);
            assert!(DEFAULT_PAIRS.iter().any(|(id, _)| *id == from.id()), "{} has no default of its own", from.id());
            assert_eq!(to.category(), kind);
        }
        assert_eq!(memory.last_category(), Some(unit_named("km").expect("km").category()), "length first");
        assert_eq!(memory.dpi(), DEFAULT_DPI);
    }

    #[test]
    fn the_window_opens_at_its_default_size_then_at_the_size_it_was_left_at_never_under_the_minimum() {
        let size = |width, height| LogicalSize { width, height };
        let mut memory = ConverterMemory::default();
        assert_eq!(memory.window_size(), size(680.0, 460.0));
        memory.keep_window_size(size(680.0, 460.0), size(999.6, 700.2));
        assert_eq!(memory.window_size(), size(1000.0, 700.0), "whole DIPs");
        memory.keep_window_size(size(1000.0, 700.0), size(400.0, 300.0));
        assert_eq!(memory.window_size(), size(560.0, 360.0), "the minimum is the floor");
    }

    #[test]
    fn a_window_a_short_screen_shrank_does_not_shrink_the_size_asked_for() {
        let size = |width, height| LogicalSize { width, height };
        let mut memory = ConverterMemory::default();
        memory.keep_window_size(size(680.0, 460.0), size(1000.0, 700.0));
        // Opened on a short work area, clamped to 800 x 500, closed as it was.
        memory.keep_window_size(size(800.0, 500.0), size(800.0, 500.0));
        assert_eq!(memory.window_size(), size(1000.0, 700.0), "still what was asked for");
        // Sized there by the person: that is the new ask.
        memory.keep_window_size(size(800.0, 500.0), size(760.0, 480.0));
        assert_eq!(memory.window_size(), size(760.0, 480.0));
        // A tall screen opens the size remembered.
        assert_eq!(ConverterMemory::default().window_size(), size(680.0, 460.0));
    }

    #[test]
    fn a_kind_keeps_its_last_pair_and_the_last_kind_shown_comes_back() {
        let (kg, lb, st) = (unit_named("kg").expect("kg"), unit_named("lb").expect("lb"), unit_named("st").expect("st"));
        let mut memory = ConverterMemory::default();
        memory.remember(kg.category(), st, kg);
        assert_eq!(memory.pair(kg.category()), Some((st, kg)));
        assert_eq!(memory.last_category(), Some(kg.category()));
        assert_eq!(memory.to_beside(kg.category(), lb), kg, "the remembered To");
        assert_eq!(memory.to_beside(kg.category(), kg), st, "never the From itself");
        let (km, mi) = (unit_named("km").expect("km"), unit_named("mi").expect("mi"));
        assert_eq!(memory.pair(km.category()), Some((km, mi)), "another kind keeps its default");
    }
}
