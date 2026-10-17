//! An open sheet laid out: a recessed panel inside its card, 16 in from the
//! card's sides, hanging from the row whose button opened it or opening its
//! group's card. Its title, then each line: keycaps in a column as wide as the
//! widest chord, what they do beside them, or a statement wrapped across the
//! panel. Its height lands on a multiple of 4.

// -- Crate Imports --
use super::{SheetOwner, cap_text};
use crate::locale::Catalog;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{keycap_width, wrap};
use crate::ui::settings::copy::{Sheet, SheetLine};
use crate::ui::settings::layout::rect;

/// The panel's inset from its card's sides, its padding, and the room left
/// under it (and over it, atop a group's card).
pub(in crate::ui) const SHEET_INSET: f32 = 16.0;
pub(in crate::ui) const SHEET_PADDING: f32 = 12.0;
pub(in crate::ui) const SHEET_GAP: f32 = 12.0;
pub(in crate::ui) const TITLE_LINE: f32 = 20.0;
const TITLE_GAP: f32 = 8.0;
pub(in crate::ui) const CHORD_LINE: f32 = 24.0;
pub(in crate::ui) const TEXT_LINE: f32 = 16.0;
const TEXT_GAP: f32 = 8.0;
/// The room each side of the "+" between two keycaps, and after the keys.
pub(in crate::ui) const PLUS_GAP: f32 = 4.0;
const KEYS_AFTER: f32 = 16.0;

/// One line of a laid-out sheet, its top down from the panel's top.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct SheetRow {
    pub(in crate::ui) top: f32,
    /// The keycaps' words; none for a statement.
    pub(in crate::ui) caps: Vec<String>,
    pub(in crate::ui) lines: Vec<String>,
}

/// An open sheet, laid out.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct SheetLayout {
    pub(in crate::ui) owner: SheetOwner,
    pub(in crate::ui) bounds: LogicalRect,
    pub(in crate::ui) title: String,
    /// How far what keycaps do starts past the panel's padding.
    pub(in crate::ui) keys_width: f32,
    pub(in crate::ui) rows: Vec<SheetRow>,
}

/// `sheet` laid out across the column from `left` to `right`, its top at
/// `top`, in `catalog`'s words.
pub(in crate::ui) fn lay_out_sheet(
    (owner, sheet): (SheetOwner, &Sheet),
    (left, right, top): (f32, f32, f32),
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> SheetLayout {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let plus = caption("+") + PLUS_GAP * 2.0;
    let chord_width = |caps: &[String]| {
        let keys: f32 = caps.iter().map(|cap| keycap_width(measure(cap, TextStyle::Label))).sum();
        keys + plus * caps.len().saturating_sub(1) as f32
    };
    let chords: Vec<Vec<String>> = sheet
        .lines
        .iter()
        .map(|line| match line {
            SheetLine::Keys(parts, _) => parts.iter().map(|part| cap_text(part, catalog).to_owned()).collect(),
            SheetLine::Text(_) => Vec::new(),
        })
        .collect();
    let widest = chords.iter().map(|caps| chord_width(caps)).fold(0.0, f32::max);
    let keys_width = if widest > 0.0 { (widest + KEYS_AFTER).ceil() } else { 0.0 };
    let (left, right) = (left + SHEET_INSET, right - SHEET_INSET);
    let inner = right - left - SHEET_PADDING * 2.0;
    let mut y = SHEET_PADDING + TITLE_LINE + TITLE_GAP;
    let mut rows = Vec::new();
    for (line, caps) in sheet.lines.iter().zip(chords) {
        let row = match line {
            SheetLine::Keys(_, meaning) => {
                let lines = wrap(&caption, catalog.text(*meaning), (inner - keys_width).max(80.0));
                let height = CHORD_LINE.max(lines.len() as f32 * TEXT_LINE + 8.0);
                let row = SheetRow { top: y, caps, lines };
                y += height;
                row
            }
            SheetLine::Text(text) => {
                if !rows.is_empty() {
                    y += TEXT_GAP;
                }
                let lines = wrap(&caption, catalog.text(*text), inner.max(80.0));
                let row = SheetRow { top: y, caps, lines };
                y += row.lines.len() as f32 * TEXT_LINE;
                row
            }
        };
        rows.push(row);
    }
    let height = ((y + SHEET_PADDING) / 4.0).ceil() * 4.0;
    SheetLayout {
        owner,
        bounds: rect(left, top, right, top + height),
        title: catalog.text(sheet.title).to_owned(),
        keys_width,
        rows,
    }
}
