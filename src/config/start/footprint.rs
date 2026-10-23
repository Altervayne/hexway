//! Footprints any width by any height, for the items that are not tiles: a
//! group, a label and a tab panel take `size = <token>` or
//! `size = <columns>x<rows>`. A
//! token reads as its locked footprint (a group's `small` as medium, as it
//! always has); a pair is clamped to its class's bounds as it is read, said
//! once, and never written back, so an edit elsewhere leaves the line as it
//! is. A group writes a token whenever one has its footprint, so an older
//! build reads it exactly; a label and a tab panel always write the pair.

// -- Crate Imports --
use super::flow::{GRID_COLUMNS, GRID_ROWS};
use super::problem::StartRecordSink;
use super::size::TileSize;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::values::read_value;

/// Columns by rows, in cells of Start's grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Footprint {
    pub columns: u32,
    pub rows: u32,
}

impl Footprint {
    pub const fn new(columns: u32, rows: u32) -> Footprint {
        Footprint { columns, rows }
    }

    pub fn cells(self) -> (u32, u32) {
        (self.columns, self.rows)
    }

    /// The pair `settings.ini` writes: `12x2`.
    pub fn text(self) -> String {
        format!("{}x{}", self.columns, self.rows)
    }
}

/// The footprints a class takes, and the one it has when none is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FootprintBounds {
    pub minimum: Footprint,
    pub maximum: Footprint,
    pub default: Footprint,
    /// What the `small` token reads as.
    small: Footprint,
    /// Whether the class writes a size's token when one has the footprint.
    tokens: bool,
}

impl FootprintBounds {
    /// `footprint` held inside the bounds, each side on its own.
    pub fn clamp(self, footprint: Footprint) -> Footprint {
        Footprint {
            columns: footprint.columns.clamp(self.minimum.columns, self.maximum.columns),
            rows: footprint.rows.clamp(self.minimum.rows, self.maximum.rows),
        }
    }

    /// What `size` is written as: a token for a class that writes them and a
    /// footprint one has (never `small`, which a group reads as medium),
    /// else the pair.
    pub(in crate::config) fn written(self, footprint: Footprint) -> String {
        match TileSize::of_footprint(footprint).filter(|_| self.tokens) {
            Some(size) if size != TileSize::Small => size.token().to_owned(),
            _ => footprint.text(),
        }
    }

    /// A written `size` value as this class reads it, held inside the
    /// bounds; `None` when it cannot be read.
    pub(in crate::config) fn read(self, raw_value: &str) -> Option<Footprint> {
        let footprint = match parse_size(raw_value).ok()? {
            Written::Token(TileSize::Small) => self.small,
            Written::Token(size) => size.footprint(),
            Written::Pair(pair) => pair,
        };
        Some(self.clamp(footprint))
    }
}

/// A group: 1 x 1 to the whole grid, medium by default.
pub const GROUP_FOOTPRINTS: FootprintBounds = FootprintBounds {
    minimum: Footprint::new(1, 1),
    maximum: Footprint::new(GRID_COLUMNS, GRID_ROWS),
    default: Footprint::new(2, 2),
    small: Footprint::new(2, 2),
    tokens: true,
};

/// A label: two cells wide at the least, four by one by default.
pub const LABEL_FOOTPRINTS: FootprintBounds = FootprintBounds {
    minimum: Footprint::new(2, 1),
    maximum: Footprint::new(GRID_COLUMNS, GRID_ROWS),
    default: Footprint::new(4, 1),
    small: Footprint::new(1, 1),
    tokens: false,
};

/// A tab panel: its tab strip and at least two rows of tiles, four cells
/// wide at the least, six by four by default.
pub const PANEL_FOOTPRINTS: FootprintBounds = FootprintBounds {
    minimum: Footprint::new(4, 3),
    maximum: Footprint::new(GRID_COLUMNS, GRID_ROWS),
    default: Footprint::new(6, 4),
    small: Footprint::new(4, 3),
    tokens: false,
};

/// A `size` value as written: a token, or a pair not yet clamped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Token(TileSize),
    Pair(Footprint),
}

const EXPECTED_SIZE: &str = "small, medium, wide, large, or columns x rows (12x2)";

/// Read a `size` value: a token ignoring case, or two whole numbers either
/// side of the first `x`, spaces around them allowed.
fn parse_size(raw_value: &str) -> Result<Written, &'static str> {
    let value = raw_value.trim();
    if let Ok(size) = TileSize::parse(value) {
        return Ok(Written::Token(size));
    }
    let (columns, rows) = value.split_once(['x', 'X']).ok_or(EXPECTED_SIZE)?;
    let number = |side: &str| -> Result<u32, &'static str> {
        let side = side.trim();
        if side.is_empty() || !side.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(EXPECTED_SIZE);
        }
        side.parse::<u32>().map_err(|_| EXPECTED_SIZE)
    };
    Ok(Written::Pair(Footprint::new(number(columns)?, number(rows)?)))
}

/// A record's `size` within `bounds`: the default when absent or unreadable
/// (said), a pair outside the bounds clamped (said).
pub(in crate::config) fn read_footprint(
    section: &IniSection,
    sink: &mut StartRecordSink<'_>,
    bounds: FootprintBounds,
) -> Footprint {
    let read = read_value(section, "size", parse_size, bounds.default.text(), sink.diagnostics);
    let Some((written, entry)) = read else {
        return bounds.default;
    };
    let footprint = match written {
        Written::Token(TileSize::Small) => bounds.small,
        Written::Token(size) => size.footprint(),
        Written::Pair(pair) => pair,
    };
    let held = bounds.clamp(footprint);
    if held != footprint {
        sink.diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::ValueOutOfRange {
                section: section.name.clone(),
                key: entry.key.clone(),
                value: entry.value.clone(),
                minimum: bounds.minimum.text(),
                maximum: bounds.maximum.text(),
                used: held.text(),
            },
        ));
    }
    held
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Footprint, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, PANEL_FOOTPRINTS, Written, parse_size};
    use crate::config::start::flow::{GRID_COLUMNS, GRID_ROWS};
    use crate::config::start::size::TileSize;

    #[test]
    fn every_class_reaches_the_whole_stored_grid_and_no_further() {
        for bounds in [GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, PANEL_FOOTPRINTS] {
            assert_eq!(bounds.maximum, Footprint::new(GRID_COLUMNS, GRID_ROWS));
            assert_eq!(bounds.read("12x99"), Some(Footprint::new(12, 12)));
        }
    }

    #[test]
    fn sizes_parse_as_tokens_or_pairs_and_anything_else_is_unreadable() {
        let pair = |columns, rows| Ok(Written::Pair(Footprint::new(columns, rows)));
        assert_eq!(parse_size("Wide"), Ok(Written::Token(TileSize::Wide)));
        assert_eq!(parse_size("4x2"), pair(4, 2));
        assert_eq!(parse_size(" 4 x 2 "), pair(4, 2));
        assert_eq!(parse_size("4X2"), pair(4, 2));
        assert_eq!(parse_size("0x3"), pair(0, 3), "read, then clamped");
        assert_eq!(parse_size("12x99"), pair(12, 99));
        for unreadable in ["3x", "x2", "-1x2", "+1x2", "3x2x1", "4294967296x2", "3*2", "3\u{D7}2", "", "tall"] {
            assert!(parse_size(unreadable).is_err(), "{unreadable:?}");
        }
    }

    #[test]
    fn each_class_holds_its_bounds() {
        assert_eq!(GROUP_FOOTPRINTS.clamp(Footprint::new(0, 0)), Footprint::new(1, 1));
        assert_eq!(GROUP_FOOTPRINTS.clamp(Footprint::new(99_999, 99_999)), Footprint::new(12, 12));
        assert_eq!(LABEL_FOOTPRINTS.clamp(Footprint::new(1, 1)), Footprint::new(2, 1));
        assert_eq!(LABEL_FOOTPRINTS.default, Footprint::new(4, 1));
        assert_eq!(GROUP_FOOTPRINTS.default, TileSize::Medium.footprint());
    }

    #[test]
    fn a_group_writes_a_token_whenever_one_fits_exactly_and_a_label_never() {
        let group = |columns, rows| GROUP_FOOTPRINTS.written(Footprint::new(columns, rows));
        assert_eq!(group(2, 2), "medium");
        assert_eq!(group(4, 2), "wide");
        assert_eq!(group(4, 4), "large");
        assert_eq!(group(1, 1), "1x1", "small reads as medium on a group");
        assert_eq!(group(12, 2), "12x2");
        assert_eq!(LABEL_FOOTPRINTS.written(Footprint::new(4, 2)), "4x2");
    }

    #[test]
    fn every_stored_token_reads_as_its_locked_footprint_and_small_as_medium_on_a_group() {
        for (token, footprint) in [("small", (2, 2)), ("medium", (2, 2)), ("wide", (4, 2)), ("large", (4, 4))] {
            let read = GROUP_FOOTPRINTS.read(token).map(Footprint::cells);
            assert_eq!(read, Some(footprint), "{token}");
            let written = GROUP_FOOTPRINTS.written(Footprint::new(footprint.0, footprint.1));
            assert_eq!(GROUP_FOOTPRINTS.read(&written).map(Footprint::cells), Some(footprint), "{token}");
        }
        assert_eq!(GROUP_FOOTPRINTS.read("99999x99999"), Some(Footprint::new(12, 12)));
        assert_eq!(LABEL_FOOTPRINTS.read("0x0"), Some(Footprint::new(2, 1)));
        assert_eq!(GROUP_FOOTPRINTS.read("3x2x1"), None);
    }
}
