//! The converter window's tips: what a unit's line in the picker says (the
//! unit's own tip, then a line for each flag it carries), Swap's word with
//! its keys as chips, and what the Colour page's CMYK row is; the history
//! window's action icons use the same kind of tip. The window only says what
//! a tip holds and where its control sits; the application owns the rest,
//! when it shows, and the surface it shows on.

// -- Crate Imports --
use super::colour_model::ColourRow;
use super::colour_page::CMYK_NOTE;
use super::keys::{KeyCommand, command_parts};
use super::picker::PickerLine;
use super::rail_rows::Tool;
use super::window::{ConverterState, ConverterTarget};
use crate::locale::{Catalog, TextKey};
use crate::render::LogicalRect;
use crate::ui::copy::KeyPart;
use crate::ui::start::converter_core::UnitRef;

const SWAP: TextKey = TextKey::new("converter.swap");
const HISTORICAL: TextKey = TextKey::new("converter.flag_historical");
const APPROXIMATE: TextKey = TextKey::new("converter.flag_approximate");
const BRAND: TextKey = TextKey::new("converter.flag_brand");

/// Which control a tip is about. A unit is named by its place among the
/// picker's lines, which holds while the picker stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConverterTipOwner {
    Swap,
    Unit(usize),
    /// The Colour page's CMYK row.
    Cmyk,
    /// An action icon of a row of the history window.
    HistoryAction(crate::ui::RowAct),
    /// A segment of the history window's view toggle.
    HistoryView(crate::ui::HistoryView),
    /// The history window's Remove over a selection, while it shows only
    /// its cross.
    HistoryRemove,
}

/// A tip: its owner, the lines it says, the keys it shows as chips and the
/// control's bounds in the window's DIPs. One called for by the keyboard's
/// focus shows at once; one called for by the pointer waits for its rest.
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterTip {
    pub owner: ConverterTipOwner,
    pub words: Vec<String>,
    pub chord: Vec<KeyPart>,
    pub anchor: LogicalRect,
    pub immediate: bool,
}

/// The lines of `unit`'s tip: its words, then a line for each flag it
/// carries. Empty for a unit with neither.
pub(super) fn unit_words(unit: UnitRef, catalog: &Catalog) -> Vec<String> {
    let flags = [(unit.is_historical(), HISTORICAL), (unit.is_approximate(), APPROXIMATE), (unit.is_brand(), BRAND)];
    unit.tip()
        .into_iter()
        .chain(flags.into_iter().filter_map(|(carried, line)| carried.then_some(line)))
        .map(|line| catalog.text(line).to_owned())
        .collect()
}

impl ConverterState {
    /// The tip `target` carries when its control sits at `anchor`, if it
    /// carries one.
    pub(in crate::ui) fn tip_at(&self, target: ConverterTarget, anchor: LogicalRect, catalog: &Catalog) -> Option<ConverterTip> {
        let (owner, words, chord) = match target {
            ConverterTarget::Swap => (ConverterTipOwner::Swap, vec![catalog.text(SWAP).to_owned()], command_parts(KeyCommand::Swap, catalog)),
            ConverterTarget::Picker(unit) => {
                let place = self.picker.as_ref()?.lines().iter().position(|line| *line == PickerLine::Unit(unit))?;
                (ConverterTipOwner::Unit(place), unit_words(unit, catalog), Vec::new())
            }
            ConverterTarget::Row(at) if self.tools.shown() == Some(Tool::Colour) && ColourRow::ALL.get(at) == Some(&ColourRow::Cmyk) => {
                (ConverterTipOwner::Cmyk, vec![catalog.text(CMYK_NOTE).to_owned()], Vec::new())
            }
            _ => return None,
        };
        (!words.is_empty()).then_some(ConverterTip { owner, words, chord, anchor, immediate: false })
    }
}
